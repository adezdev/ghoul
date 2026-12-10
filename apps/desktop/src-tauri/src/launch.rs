//! Install and launch pipeline for the desktop app.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ghoul_core::types::Channel;
use ghoul_core::{LaunchUri, client_arguments};
use ghoul_deploy::install::{
    InstallError, InstallOptions, InstallProgress, InstallStage, Installation, Installer, Layout,
    ProgressSink,
};
use ghoul_deploy::source::ClientVersion;
use ghoul_deploy::{DeploymentSource, RobloxSource, SourceError};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::client_files;
use crate::state::{AppState, LaunchRequest, notify};
use crate::types::{LaunchDone, LaunchFailure, LaunchProgress, LaunchStage};
use crate::windows;

/// How often a running install repeats its last progress snapshot.
const HEARTBEAT: Duration = Duration::from_secs(10);
/// Minimum time between two progress events at the same stage.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

/// An error from the install and launch pipeline.
#[derive(Debug, thiserror::Error)]
enum LaunchError {
    #[error("the launch link is not valid: {0}")]
    Uri(#[from] ghoul_core::LaunchUriError),
    #[error("the network client could not start: {0}")]
    Source(#[from] ghoul_deploy::SourceError),
    #[error("the client could not be installed: {0}")]
    Install(#[from] ghoul_deploy::InstallError),
    #[error("the client could not be started: {0}")]
    Start(#[from] ghoul_platform::PlatformError),
    #[error("the installed client could not be removed: {0}")]
    Repair(std::io::Error),
    #[error("the launch was cancelled")]
    Cancelled,
}

impl LaunchError {
    fn message(&self) -> &'static str {
        match self {
            Self::Uri(_) => "The launch link is not valid.",
            Self::Source(error) if stalled_source(error) => {
                "The download stopped making progress. Check your network connection and try again."
            }
            Self::Install(error) if stalled_install(error) => {
                "The download stopped making progress. Check your network connection and try again."
            }
            Self::Source(_) | Self::Install(_) => {
                "The client could not be installed. Check your network connection and try again."
            }
            Self::Start(_) => "The client was installed but could not start.",
            Self::Repair(_) => {
                "The installed client could not be removed. Close Roblox and try again."
            }
            Self::Cancelled => "The launch was cancelled.",
        }
    }
}

fn stalled_source(error: &SourceError) -> bool {
    matches!(error, SourceError::Stalled { .. })
}

fn stalled_install(error: &InstallError) -> bool {
    match error {
        InstallError::Source(source) => stalled_source(source),
        InstallError::Download { source, .. } => source
            .downcast_ref::<InstallError>()
            .is_some_and(stalled_install),
        _ => false,
    }
}

/// Where a launch shows its progress.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Presentation {
    /// A separate launch window, for game links and tray starts.
    Splash,
    /// The main window, for Install, Launch and Repair on the Home page.
    MainWindow,
}

/// The details of a running launch.
#[derive(Clone)]
pub(crate) struct Request {
    uri: Option<String>,
    repair: bool,
    start: bool,
    presentation: Presentation,
}

impl Request {
    /// Builds a request that shows the launch window.
    pub(crate) fn new(uri: Option<String>, repair: bool, start: bool) -> Self {
        Self {
            uri,
            repair,
            start,
            presentation: Presentation::Splash,
        }
    }

    /// Builds a request from the main window controls.
    pub(crate) fn in_app(repair: bool, start: bool) -> Self {
        Self {
            uri: None,
            repair,
            start,
            presentation: Presentation::MainWindow,
        }
    }
}

/// Starts a launch in the background.
///
/// The calling thread never creates or shows a window. Tauri deadlocks when a
/// synchronous command or an event handler builds a webview window on Windows,
/// so the window and the pipeline run on other threads.
pub(crate) fn start(app: AppHandle, request: Request) {
    let cancel = Arc::new(AtomicBool::new(false));
    let (settings, root) = {
        let state = app.state::<AppState>();
        if state.launching.swap(true, Ordering::SeqCst) {
            tracing::info!("a launch is already running");
            return;
        }
        state.splash_ready_flag.store(false, Ordering::SeqCst);
        if let Ok(mut slot) = state.cancel.lock() {
            *slot = Some(Arc::clone(&cancel));
        }
        if let Ok(mut slot) = state.last_launch.lock() {
            *slot = Some(LaunchRequest {
                uri: request.uri.clone(),
                repair: request.repair,
                start: request.start,
                presentation: request.presentation,
            });
        }
        (state.settings(), state.install_root())
    };

    tracing::info!(
        presentation = ?request.presentation,
        repair = request.repair,
        start = request.start,
        "launch: requested"
    );

    let channel = settings.channel().clone();
    let ready = Arc::clone(&app.state::<AppState>().splash_ready);
    let ready_flag = Arc::clone(&app.state::<AppState>().splash_ready_flag);
    let task_cancel = Arc::clone(&cancel);
    let presentation = request.presentation;

    let task: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> =
        Box::pin(async move {
            if !present(&app, presentation).await {
                app.state::<AppState>()
                    .launching
                    .store(false, Ordering::SeqCst);
                if let Ok(mut slot) = app.state::<AppState>().cancel.lock() {
                    *slot = None;
                }
                emit_error(&app, "The launch window could not be shown.");
                return;
            }
            let result = run(
                &app,
                request.uri.as_deref(),
                channel,
                root,
                &ready,
                &ready_flag,
                task_cancel,
                request.repair,
                request.start,
                presentation,
            )
            .await;
            let state = app.state::<AppState>();
            state.launching.store(false, Ordering::SeqCst);
            if let Ok(mut slot) = state.cancel.lock() {
                *slot = None;
            }
            match result {
                Ok(()) => {}
                Err(LaunchError::Cancelled) => {
                    tracing::info!("launch: cancelled");
                    windows::destroy_splash(&app);
                    if let Err(error) = app.emit("launch:cancelled", ()) {
                        tracing::debug!(%error, "could not send the cancellation");
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "launch failed");
                    emit_error(&app, error.message());
                }
            }
        });
    tauri::async_runtime::spawn(task);
}

async fn present(app: &AppHandle, presentation: Presentation) -> bool {
    match presentation {
        Presentation::Splash => {
            let app = app.clone();
            let shown = tauri::async_runtime::spawn_blocking(move || {
                windows::show_splash(&app).map(|_| ())
            })
            .await;
            match shown {
                Ok(Ok(())) => true,
                Ok(Err(error)) => {
                    tracing::error!(%error, "could not show the launch window");
                    false
                }
                Err(error) => {
                    tracing::error!(%error, "the launch window task failed");
                    false
                }
            }
        }
        Presentation::MainWindow => match windows::show_main(app) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(%error, "could not show the main window");
                true
            }
        },
    }
}

/// Stops the current launch at the next package boundary.
pub(crate) fn cancel(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(slot) = state.cancel.lock()
        && let Some(flag) = slot.as_ref()
    {
        tracing::info!("launch: cancel requested");
        flag.store(true, Ordering::SeqCst);
    }
    windows::destroy_splash(app);
    if let Err(error) = app.emit("launch:cancelled", ()) {
        tracing::debug!(%error, "could not send the cancellation");
    }
}

/// Starts the last launch again.
pub(crate) fn retry(app: AppHandle) {
    let request = app
        .state::<AppState>()
        .last_launch
        .lock()
        .ok()
        .and_then(|slot| slot.clone());
    if let Some(request) = request {
        let mut next = Request::new(request.uri, request.repair, request.start);
        next.presentation = request.presentation;
        start(app, next);
    }
}

#[allow(clippy::too_many_arguments)]
async fn run(
    app: &AppHandle,
    uri: Option<&str>,
    default_channel: Channel,
    root: PathBuf,
    ready: &Notify,
    ready_flag: &AtomicBool,
    cancel: Arc<AtomicBool>,
    repair: bool,
    start_client: bool,
    presentation: Presentation,
) -> Result<(), LaunchError> {
    let link = uri.map(LaunchUri::parse).transpose()?;
    let mut channel = default_channel;
    if let Some(link) = &link
        && let Some(value) = link.field("channel").filter(|value| !value.is_empty())
    {
        match Channel::new(value) {
            Ok(chosen) => channel = chosen,
            Err(error) => {
                tracing::warn!(%error, "ignored an invalid channel in the launch link");
            }
        }
    }

    if presentation == Presentation::Splash {
        wait_ready(ready, ready_flag).await;
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(LaunchError::Cancelled);
    }

    emit_resolving(app);
    tracing::info!(
        channel = channel.as_str(),
        "launch: checking the client version"
    );
    let client = RobloxSource::new()?.client_version(&channel).await?;
    tracing::info!(
        version = client.version(),
        upload = client.upload().as_str(),
        "launch: client version known"
    );
    if cancel.load(Ordering::SeqCst) {
        return Err(LaunchError::Cancelled);
    }

    let installation = install_client(app, &client, root, repair, Arc::clone(&cancel)).await?;
    if cancel.load(Ordering::SeqCst) {
        return Err(LaunchError::Cancelled);
    }
    client_files::write_install_record(installation.path(), channel.as_str());
    tracing::info!(
        version = installation.client().version(),
        reused = installation.reused(),
        bytes = installation.bytes(),
        "launch: install finished"
    );

    let version = installation.client().version().to_string();
    let executable = installation.path().join("RobloxPlayerBeta.exe");

    if start_client {
        emit(
            app,
            LaunchProgress {
                stage: LaunchStage::Starting,
                percent: 100,
                downloaded: 0,
                total: 0,
            },
        );
        log_link(link.as_ref());
        let arguments = client_arguments(link.as_ref());
        let borrowed: Vec<&OsStr> = arguments.iter().map(OsString::as_os_str).collect();
        tracing::info!(%version, path = %executable.display(), "launch: starting the client");
        let child = ghoul_platform::launch_client(&executable, &borrowed)?;
        tracing::info!(%version, path = %executable.display(), "client started");
        {
            let state = app.state::<AppState>();
            state.session_started();
            notify(app);
        }
        monitor(app.clone(), child);
    }

    if let Err(error) = app.emit(
        "launch:done",
        LaunchDone {
            version,
            started: start_client,
        },
    ) {
        tracing::warn!(%error, "could not send the launch result");
    }
    if presentation == Presentation::Splash {
        tokio::time::sleep(Duration::from_millis(900)).await;
        windows::destroy_splash(app);
    }
    Ok(())
}

async fn install_client(
    app: &AppHandle,
    client: &ClientVersion,
    root: PathBuf,
    repair: bool,
    cancel: Arc<AtomicBool>,
) -> Result<Installation, LaunchError> {
    let layout = Layout::new(&root);
    if repair {
        let directory = layout.version_dir(client.upload());
        tracing::info!(path = %directory.display(), "launch: removing the client for repair");
        match tokio::fs::remove_dir_all(&directory).await {
            Ok(()) => tracing::info!(path = %directory.display(), "removed the client for repair"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => return Err(LaunchError::Repair(source)),
        }
    }

    let options = InstallOptions {
        cancel: Some(Arc::clone(&cancel)),
        ..InstallOptions::default()
    };
    let installer = Installer::with_options(RobloxSource::new()?, layout, options);
    let progress = WebProgress::new(app.clone());
    let mut install = Box::pin(installer.ensure(client, &progress));
    let result = loop {
        tokio::select! {
            finished = &mut install => break finished,
            () = tokio::time::sleep(HEARTBEAT) => progress.heartbeat(),
        }
    };
    result.map_err(|error| match error {
        InstallError::Cancelled => LaunchError::Cancelled,
        other => LaunchError::Install(other),
    })
}

async fn wait_ready(ready: &Notify, flag: &AtomicBool) {
    let result = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if flag.load(Ordering::SeqCst) {
                return;
            }
            ready.notified().await;
        }
    })
    .await;
    if result.is_err() {
        tracing::warn!("the launch window did not report ready; starting anyway");
    }
}

fn monitor(app: AppHandle, mut child: std::process::Child) {
    std::thread::spawn(move || {
        match child.wait() {
            Ok(status) => tracing::info!(?status, "client exited"),
            Err(error) => tracing::warn!(%error, "could not wait for the client"),
        }
        {
            let state = app.state::<AppState>();
            state.session_ended();
            crate::presence::set_idle(&app);
            notify(&app);
        }
    });
}

struct WebProgress {
    app: AppHandle,
    last: Mutex<Option<(LaunchProgress, Instant)>>,
}

impl WebProgress {
    fn new(app: AppHandle) -> Self {
        Self {
            app,
            last: Mutex::new(None),
        }
    }

    fn heartbeat(&self) {
        let last = self
            .last
            .lock()
            .ok()
            .and_then(|state| state.as_ref().map(|(progress, _)| progress.clone()));
        if let Some(progress) = last {
            emit(&self.app, progress);
        }
    }
}

impl ProgressSink for WebProgress {
    fn update(&self, progress: &InstallProgress) {
        let stage = match progress.stage() {
            InstallStage::Resolving => LaunchStage::Resolving,
            InstallStage::Finishing | InstallStage::Done => LaunchStage::Finishing,
            _ => LaunchStage::Downloading,
        };
        let next = LaunchProgress {
            stage,
            percent: progress.percent(),
            downloaded: progress.downloaded_bytes(),
            total: progress.total_bytes(),
        };
        let now = Instant::now();
        {
            let Ok(last) = self.last.lock() else {
                tracing::warn!("install progress lock is poisoned");
                return;
            };
            if let Some((previous, emitted_at)) = last.as_ref()
                && previous.stage == next.stage
                && now.duration_since(*emitted_at) < PROGRESS_INTERVAL
            {
                return;
            }
        }
        if let Ok(mut state) = self.last.lock() {
            *state = Some((next.clone(), now));
        }
        emit(&self.app, next);
    }
}

/// Logs how the client is started without writing a launch ticket.
///
/// The link carries a ticket for a game launch, so only the launch mode is
/// logged, and the client arguments are never written to the log.
fn log_link(link: Option<&LaunchUri>) {
    if let Some(link) = link {
        tracing::info!(
            mode = link.launch_mode().unwrap_or("none"),
            "launch: starting the client for a game link"
        );
    } else {
        tracing::info!("launch: starting the client on its home experience");
    }
}

fn emit_resolving(app: &AppHandle) {
    emit(
        app,
        LaunchProgress {
            stage: LaunchStage::Resolving,
            percent: 0,
            downloaded: 0,
            total: 0,
        },
    );
}

fn emit(app: &AppHandle, progress: LaunchProgress) {
    if let Err(error) = app.emit("launch:progress", progress) {
        tracing::debug!(%error, "could not send install progress");
    }
}

fn emit_error(app: &AppHandle, message: &str) {
    let failure = LaunchFailure {
        message: message.to_string(),
    };
    if let Err(error) = app.emit("launch:error", failure) {
        tracing::warn!(%error, "could not send the launch error");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ghoul_core::LaunchUri;
    use tracing_subscriber::fmt::MakeWriter;

    /// A recorded game link. The ticket value and the place are made up.
    const RECORDED_LINK: &str = "roblox-player:1+launchmode:play+gameinfo:GHOULTESTTICKET0000+launchtime:1765339200123+placelauncherurl:https%3A%2F%2Fassetgame.roblox.com%2Fgame%2Fplacelauncher.ashx%3FplaceId%3D920587237+robloxLocale:en_us";
    const TICKET: &str = "GHOULTESTTICKET0000";

    /// A log writer that keeps every byte in memory.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Sink {
        fn text(&self) -> String {
            let bytes = self.0.lock().expect("sink lock");
            String::from_utf8_lossy(&bytes).into_owned()
        }
    }

    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("sink lock").extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Sink {
        type Writer = Self;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    #[test]
    fn a_launch_ticket_never_reaches_the_log() {
        let sink = Sink::default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(sink.clone())
            .with_ansi(false)
            .finish();
        let link = LaunchUri::parse(RECORDED_LINK).expect("the recorded link parses");

        tracing::subscriber::with_default(subscriber, || {
            super::log_link(Some(&link));
            super::log_link(None);
            tracing::debug!(link = ?link, "a link as the core Debug prints it");
        });

        let log = sink.text();
        assert!(
            log.contains("mode=\"play\""),
            "the launch mode is logged: {log}"
        );
        assert!(
            log.contains("home experience"),
            "the home launch is logged: {log}"
        );
        assert!(log.contains("<redacted>"), "the link is redacted: {log}");
        assert!(!log.contains(TICKET), "the ticket reached the log: {log}");
        assert!(
            !log.contains("gameinfo:"),
            "the ticket field reached the log: {log}"
        );
    }
}
