//! Ghoul self-update staging and status.
//!
//! A check runs after a normal start. It never runs for a game launch and its
//! network timeout is short. A downloaded update is verified by the updater
//! plugin and stored for the next start, which installs it before the user
//! continues.

use std::ffi::OsStr;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::client_files;
use crate::state::{AppState, notify};
use crate::types::{UpdateStatus, UpdateView};

const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Deserialize, Serialize)]
struct Pending {
    version: String,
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
    let checked_at = client_files::now_millis();
    let announced = match tokio::time::timeout(CHECK_TIMEOUT, updater.check()).await {
        Ok(Ok(Some(update))) => update,
        Ok(Ok(None)) => {
            let state = app.state::<AppState>();
            let paths = state.paths.clone();
            let directory = updates_dir(&paths);
            clear_pending(&directory, &directory.join("pending.json"));
            state.set_app_update(UpdateView {
                status: UpdateStatus::Current,
                version: None,
                checked_at: Some(checked_at),
                error: None,
            });
            notify(app);
            return;
        }
        Ok(Err(error)) => {
            tracing::debug!(%error, "update check failed");
            fail(app, "The update check could not reach GitHub.");
            return;
        }
        Err(_) => {
            tracing::debug!("update check timed out");
            fail(app, "The update check timed out.");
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

async fn stage_or_install(
    app: &AppHandle,
    announced: tauri_plugin_updater::Update,
    checked_at: u64,
) {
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
            fail(app, "The update could not be installed.");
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
            fail(app, "The update could not be downloaded.");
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

    use super::{clear_pending, read_pending, stage};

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
