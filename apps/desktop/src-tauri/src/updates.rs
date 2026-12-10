//! Ghoul self-update staging and status.
//!
//! A check runs after a normal start. It never runs for a game launch and its
//! network timeout is short. A downloaded update is verified by the updater
//! plugin and stored for the next start, which installs it before the user
//! continues.

use std::ffi::OsStr;
use std::fs;
use std::future::Future;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Error as UpdaterError, Update, Updater, UpdaterExt};

use crate::client_files;
use crate::state::{AppState, notify};
use crate::types::{UpdateStatus, UpdateView};

const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Deserialize, Serialize)]
struct Pending {
    version: String,
}

enum FeedUpdate<T> {
    Unpublished,
    Current,
    Available(T),
}

#[derive(Debug, thiserror::Error)]
enum CheckError {
    #[error("The update feed could not be reached.")]
    Network,
    #[error("The update check timed out.")]
    Timeout,
    #[error("The update feed returned HTTP {0}.")]
    Http(u16),
    #[error("The update feed returned invalid JSON.")]
    Json(#[from] serde_json::Error),
    #[error("The update feed contains invalid release metadata.")]
    Manifest(#[from] UpdaterError),
}

/// Starts a background update check after a normal start.
pub(crate) fn start(app: &AppHandle, game_launch: bool) {
    if game_launch {
        return;
    }
    begin(app);
}

/// Starts a user-requested update check.
pub(crate) fn check_now(app: &AppHandle) {
    begin(app);
}

fn begin(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.app_check_running.swap(true, Ordering::SeqCst) {
        tracing::debug!("an application update check is already running");
        return;
    }
    let previous = state.app_update();
    state.set_app_update(UpdateView {
        status: UpdateStatus::Checking,
        version: previous.version,
        checked_at: previous.checked_at,
        error: None,
    });
    notify(app);

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        run(&app).await;
        app.state::<AppState>()
            .app_check_running
            .store(false, Ordering::SeqCst);
    });
}

async fn run(app: &AppHandle) {
    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(error) => {
            tracing::warn!(%error, "updater is not available");
            fail(app, "The update check is not available in this build.");
            return;
        }
    };
    let endpoint = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|config| config.get("endpoints"))
        .and_then(|endpoints| endpoints.get(0))
        .and_then(serde_json::Value::as_str)
        .and_then(|endpoint| Url::parse(endpoint).ok());
    let Some(endpoint) = endpoint else {
        fail(app, "The update feed is not configured.");
        return;
    };
    let checked_at = client_files::now_millis();
    let announced = match check_feed(&updater, CHECK_TIMEOUT, fetch_feed(endpoint)).await {
        Ok(FeedUpdate::Available(update)) => update,
        Ok(outcome) => {
            let state = app.state::<AppState>();
            let status = if matches!(outcome, FeedUpdate::Current) {
                let directory = updates_dir(&state.paths);
                if let Err(error) = tauri::async_runtime::spawn_blocking(move || {
                    clear_pending(&directory, &directory.join("pending.json"));
                })
                .await
                {
                    tracing::warn!(%error, "could not clear the staged update");
                }
                UpdateStatus::Current
            } else {
                UpdateStatus::Unpublished
            };
            state.set_app_update(UpdateView {
                status,
                version: None,
                checked_at: Some(checked_at),
                error: None,
            });
            notify(app);
            return;
        }
        Err(error) => {
            tracing::debug!(?error, "update check failed");
            fail(app, &error.to_string());
            return;
        }
    };

    if announced.version.contains(['/', '\\']) {
        tracing::warn!(version = %announced.version, "update version is not a valid file name");
        fail(app, "The update version is not valid.");
        return;
    }

    let state = app.state::<AppState>();
    state.set_app_update(UpdateView {
        status: UpdateStatus::Available,
        version: Some(announced.version.clone()),
        checked_at: Some(checked_at),
        error: None,
    });
    notify(app);
    stage_or_install(app, announced, checked_at).await;
}

async fn fetch_feed(endpoint: Url) -> Result<(StatusCode, Vec<u8>), CheckError> {
    let response = reqwest::Client::builder()
        .https_only(true)
        .user_agent(concat!("ghoul/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| request_error(&error))?
        .get(endpoint)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|error| request_error(&error))?;
    let status = response.status();
    let body = if status.is_success() && status != StatusCode::NO_CONTENT {
        response
            .bytes()
            .await
            .map_err(|error| request_error(&error))?
            .to_vec()
    } else {
        Vec::new()
    };
    Ok((status, body))
}

fn request_error(error: &reqwest::Error) -> CheckError {
    tracing::debug!(%error, "update feed request failed");
    if error.is_timeout() {
        CheckError::Timeout
    } else {
        CheckError::Network
    }
}

async fn check_feed(
    updater: &Updater,
    timeout: Duration,
    source: impl Future<Output = Result<(StatusCode, Vec<u8>), CheckError>>,
) -> Result<FeedUpdate<Update>, CheckError> {
    let (status, body) = tokio::time::timeout(timeout, source)
        .await
        .map_err(|_| CheckError::Timeout)??;
    match status {
        StatusCode::NOT_FOUND => Ok(FeedUpdate::Unpublished),
        StatusCode::NO_CONTENT => Ok(FeedUpdate::Current),
        status if status.is_success() => {
            let manifest = serde_json::from_slice(&body)?;
            let update = updater.restore_update(manifest)?;
            Ok(update.map_or(FeedUpdate::Current, FeedUpdate::Available))
        }
        status => Err(CheckError::Http(status.as_u16())),
    }
}

fn package_failure(error: &UpdaterError, fallback: &'static str) -> &'static str {
    match error {
        UpdaterError::Base64(_)
        | UpdaterError::Minisign(_)
        | UpdaterError::SignatureUtf8(_)
        | UpdaterError::SignedVersionMismatch { .. }
        | UpdaterError::MissingSignedVersion => "The update signature could not be verified.",
        UpdaterError::Reqwest(error) if error.is_timeout() => "The update download timed out.",
        _ => fallback,
    }
}

async fn stage_or_install(app: &AppHandle, announced: Update, checked_at: u64) {
    let state = app.state::<AppState>();
    let paths = state.paths.clone();
    let directory = updates_dir(&paths);
    let pending_file = directory.join("pending.json");
    let bytes_file = directory.join(format!("{}.bin", announced.version));

    if read_pending(&pending_file).is_some_and(|pending| pending.version == announced.version)
        && bytes_file.exists()
    {
        let bytes = match fs::read(&bytes_file) {
            Ok(bytes) => bytes,
            Err(error) => {
                tracing::warn!(%error, "staged update could not be read");
                fail(app, "The downloaded update could not be read.");
                return;
            }
        };
        tracing::info!(version = %announced.version, "installing the staged update");
        if let Err(error) = announced.install(&bytes) {
            tracing::warn!(%error, "staged update could not be installed");
            fail(
                app,
                package_failure(&error, "The update could not be installed."),
            );
        }
        return;
    }

    tracing::info!(version = %announced.version, "downloading an update for the next start");
    state.set_app_update(UpdateView {
        status: UpdateStatus::Downloading,
        version: Some(announced.version.clone()),
        checked_at: Some(checked_at),
        error: None,
    });
    notify(app);
    let downloaded =
        tokio::time::timeout(DOWNLOAD_TIMEOUT, announced.download(|_, _| {}, || {})).await;
    let bytes = match downloaded {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(error)) => {
            tracing::warn!(%error, "update download failed");
            fail(
                app,
                package_failure(&error, "The update could not be downloaded."),
            );
            return;
        }
        Err(_) => {
            tracing::warn!("update download timed out");
            fail(app, "The update download timed out.");
            return;
        }
    };
    if let Err(error) = stage(
        &directory,
        &bytes_file,
        &pending_file,
        &announced.version,
        &bytes,
    ) {
        tracing::warn!(%error, "update could not be staged");
        fail(app, "The update could not be stored.");
        return;
    }
    tracing::info!(version = %announced.version, "update staged for the next start");
    state.set_app_update(UpdateView {
        status: UpdateStatus::Ready,
        version: Some(announced.version),
        checked_at: Some(checked_at),
        error: None,
    });
    notify(app);
}

fn fail(app: &AppHandle, message: &str) {
    let state = app.state::<AppState>();
    let previous = state.app_update();
    state.set_app_update(UpdateView {
        status: UpdateStatus::Failed,
        version: previous.version,
        checked_at: Some(client_files::now_millis()),
        error: Some(message.to_string()),
    });
    notify(app);
}

fn updates_dir(paths: &crate::state::Paths) -> PathBuf {
    paths.data().join("updates")
}

fn stage(
    directory: &Path,
    bytes_file: &Path,
    pending_file: &Path,
    version: &str,
    bytes: &[u8],
) -> std::io::Result<()> {
    fs::create_dir_all(directory)?;
    write_atomic(bytes_file, bytes)?;
    let pending = serde_json::to_vec(&Pending {
        version: version.to_string(),
    })
    .map_err(std::io::Error::other)?;
    write_atomic(pending_file, &pending)?;
    remove_stale(directory, bytes_file);
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

fn read_pending(path: &Path) -> Option<Pending> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(%error, "pending update could not be read");
            return None;
        }
    };
    match serde_json::from_slice(&bytes) {
        Ok(pending) => Some(pending),
        Err(error) => {
            tracing::warn!(%error, "pending update is not valid");
            None
        }
    }
}

fn remove_stale(directory: &Path, current: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension() == Some(OsStr::new("bin"))
            && path != current
            && let Err(error) = fs::remove_file(&path)
        {
            tracing::debug!(%error, path = %path.display(), "could not remove an old update");
        }
    }
}

fn clear_pending(directory: &Path, pending_file: &Path) {
    if let Err(error) = fs::remove_file(pending_file)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "could not remove the pending update");
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension() == Some(OsStr::new("bin"))
            && let Err(error) = fs::remove_file(&path)
        {
            tracing::debug!(%error, path = %path.display(), "could not remove a staged update");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::future::{pending, ready};
    use std::time::Duration;

    use reqwest::StatusCode;
    use serde_json::json;
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri_plugin_updater::{Update, Updater, UpdaterExt};

    use super::{
        CheckError, FeedUpdate, check_feed, clear_pending, package_failure, read_pending, stage,
    };

    fn updater() -> Updater {
        let mut context = mock_context(noop_assets());
        context.package_info_mut().version = "1.2.3".parse().expect("test version");
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("desktop config");
        let plugins = &mut context.config_mut().plugins.0;
        plugins.insert("updater".to_string(), config["plugins"]["updater"].clone());
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .expect("create app");
        app.updater().expect("build updater")
    }

    fn feed(status: StatusCode, body: Vec<u8>) -> Result<FeedUpdate<Update>, CheckError> {
        tauri::async_runtime::block_on(check_feed(
            &updater(),
            Duration::from_secs(1),
            ready(Ok((status, body))),
        ))
    }

    fn manifest(version: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "version": version,
            "url": "https://example.invalid/setup.exe",
            "signature": "invalid signature"
        }))
        .expect("serialize manifest")
    }

    #[test]
    fn feed_404_means_unpublished() {
        assert!(matches!(
            feed(StatusCode::NOT_FOUND, b"Not Found".to_vec()),
            Ok(FeedUpdate::Unpublished)
        ));
    }

    #[test]
    fn newer_release_is_available() {
        match feed(StatusCode::OK, manifest("1.2.4")).expect("read feed") {
            FeedUpdate::Available(update) => assert_eq!(update.version, "1.2.4"),
            _ => panic!("expected an available update"),
        }
    }

    #[test]
    fn same_release_is_current() {
        assert!(matches!(
            feed(StatusCode::OK, manifest("1.2.3")),
            Ok(FeedUpdate::Current)
        ));
    }

    #[test]
    fn network_error_fails_the_check() {
        let result = tauri::async_runtime::block_on(check_feed(
            &updater(),
            Duration::from_secs(1),
            ready(Err(CheckError::Network)),
        ));
        assert!(matches!(result, Err(CheckError::Network)));
    }

    #[test]
    fn stalled_source_times_out() {
        let result =
            tauri::async_runtime::block_on(check_feed(&updater(), Duration::ZERO, pending()));
        assert!(matches!(result, Err(CheckError::Timeout)));
    }

    #[test]
    fn invalid_signature_is_a_package_failure() {
        let FeedUpdate::Available(update) =
            feed(StatusCode::OK, manifest("1.2.4")).expect("read feed")
        else {
            panic!("expected an available update");
        };
        let error = update.verify(b"installer").expect_err("reject signature");
        assert_eq!(
            package_failure(&error, "The update could not be downloaded."),
            "The update signature could not be verified."
        );
    }

    #[test]
    fn server_error_fails_the_check() {
        assert!(matches!(
            feed(StatusCode::SERVICE_UNAVAILABLE, Vec::new()),
            Err(CheckError::Http(503))
        ));
    }

    #[test]
    fn invalid_json_fails_the_check() {
        assert!(matches!(
            feed(StatusCode::OK, b"<html>".to_vec()),
            Err(CheckError::Json(_))
        ));
    }

    #[test]
    fn stages_and_reads_an_update() {
        let dir = tempfile::tempdir().expect("temp dir");
        let directory = dir.path().join("updates");
        let bytes = directory.join("0.2.0.bin");
        let pending = directory.join("pending.json");

        stage(&directory, &bytes, &pending, "0.2.0", b"package").expect("stage");
        let stored = read_pending(&pending).expect("pending");
        assert_eq!(stored.version, "0.2.0");
        assert_eq!(fs::read(&bytes).expect("bytes"), b"package");

        let newer = directory.join("0.3.0.bin");
        stage(&directory, &newer, &pending, "0.3.0", b"newer").expect("stage newer");
        assert!(!bytes.exists());
        assert_eq!(read_pending(&pending).expect("pending").version, "0.3.0");
    }

    #[test]
    fn invalid_pending_is_ignored() {
        let dir = tempfile::tempdir().expect("temp dir");
        let pending = dir.path().join("pending.json");
        fs::write(&pending, "not json").expect("write");
        assert!(read_pending(&pending).is_none());
    }

    #[test]
    fn clears_a_pending_update() {
        let dir = tempfile::tempdir().expect("temp dir");
        let pending = dir.path().join("pending.json");
        fs::write(&pending, "{}").expect("write");
        fs::write(dir.path().join("0.2.0.bin"), "bytes").expect("write");
        clear_pending(dir.path(), &pending);
        assert!(!pending.exists());
        assert!(!dir.path().join("0.2.0.bin").exists());
    }
}
