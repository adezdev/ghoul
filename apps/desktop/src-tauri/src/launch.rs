//! Install and launch pipeline for the desktop app.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ghoul_core::LaunchUri;
use ghoul_core::types::Channel;
use ghoul_deploy::RobloxSource;
use ghoul_deploy::install::{InstallProgress, InstallStage, Installer, Layout, ProgressSink};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::state::AppState;
use crate::types::{LaunchDone, LaunchFailure, LaunchProgress, LaunchStage};
use crate::windows;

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
    #[error("the launch window could not be shown: {0}")]
    Window(#[from] tauri::Error),
}

impl LaunchError {
    fn message(&self) -> &'static str {
        match self {
            Self::Uri(_) => "The launch link is not valid.",
            Self::Source(_) | Self::Install(_) => {
                "The client could not be installed. Check your network connection and try again."
            }
            Self::Start(_) => "The client was installed but could not start.",
            Self::Window(_) => "The launch window could not be shown.",
        }
    }
}

/// Starts a launch in the background and shows the launch window.
pub(crate) fn start(app: AppHandle, uri: Option<String>) {
    let settings = {
        let state = app.state::<AppState>();
        if state.launching.swap(true, Ordering::SeqCst) {
            tracing::info!("a launch is already running");
            return;
        }
        state.splash_ready_flag.store(false, Ordering::SeqCst);
        state.settings()
    };

    if let Err(error) = windows::show_splash(&app) {
        app.state::<AppState>()
            .launching
            .store(false, Ordering::SeqCst);
        tracing::error!(%error, "could not show the launch window");
        emit_error(&app, "The launch window could not be shown.");
        return;
    }

    let channel = settings.channel().clone();
    let root = settings.install_dir().map_or_else(
        || app.state::<AppState>().paths.data().to_path_buf(),
        Path::to_path_buf,
    );
    let ready = Arc::clone(&app.state::<AppState>().splash_ready);
    let ready_flag = Arc::clone(&app.state::<AppState>().splash_ready_flag);

    let task: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> =
        Box::pin(async move {
            let result = run(&app, uri.as_deref(), channel, root, &ready, &ready_flag).await;
            app.state::<AppState>()
                .launching
                .store(false, Ordering::SeqCst);
            if let Err(error) = result {
                tracing::error!(%error, "launch failed");
                emit_error(&app, error.message());
            }
        });
    tauri::async_runtime::spawn(task);
}

async fn run(
    app: &AppHandle,
    uri: Option<&str>,
    default_channel: Channel,
    root: PathBuf,
    ready: &Notify,
    ready_flag: &AtomicBool,
) -> Result<(), LaunchError> {
    let mut channel = default_channel;
    if let Some(text) = uri {
        let parsed = LaunchUri::parse(text)?;
        if let Some(value) = parsed.field("channel").filter(|value| !value.is_empty()) {
            match Channel::new(value) {
                Ok(chosen) => channel = chosen,
                Err(error) => {
                    tracing::warn!(%error, "ignored an invalid channel in the launch link");
                }
            }
        }
    }

    wait_ready(ready, ready_flag).await;

    let source = RobloxSource::new()?;
    let installer = Installer::new(source, Layout::new(&root));
    let progress = WebProgress::new(app.clone());
    let installation = Box::pin(installer.install(&channel, &progress)).await?;
    let version = installation.client().version().to_string();
    let executable = installation.path().join("RobloxPlayerBeta.exe");

    emit(
        app,
        LaunchProgress {
            stage: LaunchStage::Starting,
            percent: 100,
            downloaded: 0,
            total: 0,
        },
    );

    let arguments: Vec<&OsStr> = uri.map(|text| vec![OsStr::new(text)]).unwrap_or_default();
    let child = ghoul_platform::launch_client(&executable, &arguments)?;
    tracing::info!(%version, path = %executable.display(), "client started");
    monitor(app.clone(), child);

    if let Err(error) = app.emit("launch:done", LaunchDone { version }) {
        tracing::warn!(%error, "could not send the launch result");
    }
    tokio::time::sleep(Duration::from_millis(900)).await;
    windows::destroy_splash(app);
    Ok(())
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
        crate::presence::set_idle(&app);
    });
}

struct WebProgress {
    app: AppHandle,
    last: Mutex<(Option<LaunchStage>, u8)>,
}

impl WebProgress {
    fn new(app: AppHandle) -> Self {
        Self {
            app,
            last: Mutex::new((None, 0)),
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
        let percent = progress.percent();
        let Ok(mut last) = self.last.lock() else {
            tracing::warn!("install progress lock is poisoned");
            return;
        };
        if last.0 == Some(stage) && percent < last.1.saturating_add(5) {
            return;
        }
        *last = (Some(stage), percent);
        drop(last);
        emit(
            &self.app,
            LaunchProgress {
                stage,
                percent,
                downloaded: progress.downloaded_bytes(),
                total: progress.total_bytes(),
            },
        );
    }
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
