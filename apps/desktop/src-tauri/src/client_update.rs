//! Roblox client version checks for the home page.

use std::sync::atomic::Ordering;
use std::time::Duration;

use ghoul_core::types::Channel;
use ghoul_deploy::{DeploymentSource, RobloxSource};
use tauri::{AppHandle, Manager};

use crate::client_files;
use crate::state::{AppState, notify};
use crate::types::{UpdateStatus, UpdateView};

const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

/// Starts a client version check unless one is already running.
pub(crate) fn start(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.client_check_running.swap(true, Ordering::SeqCst) {
        tracing::debug!("a client update check is already running");
        return;
    }
    let previous = state.client_update();
    state.set_client_update(UpdateView {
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
            .client_check_running
            .store(false, Ordering::SeqCst);
    });
}

async fn run(app: &AppHandle) {
    let state = app.state::<AppState>();
    let channel_name = state.settings().channel().as_str().to_string();
    let checked_at = client_files::now_millis();

    let result = match Channel::new(channel_name) {
        Ok(channel) => {
            let task = async {
                let source = RobloxSource::new()?;
                source.client_version(&channel).await
            };
            tokio::time::timeout(CHECK_TIMEOUT, task).await
        }
        Err(error) => {
            tracing::warn!(%error, "the configured channel is not valid");
            set_failed(&state, checked_at);
            notify(app);
            return;
        }
    };

    match result {
        Ok(Ok(latest)) => {
            let installed = client_files::current_install(&state.install_root());
            let current = installed
                .as_ref()
                .is_some_and(|entry| entry.version == latest.version());
            tracing::info!(
                version = latest.version(),
                current,
                "client version check finished"
            );
            state.set_client_update(UpdateView {
                status: if current {
                    UpdateStatus::Current
                } else {
                    UpdateStatus::Available
                },
                version: Some(latest.version().to_string()),
                checked_at: Some(checked_at),
                error: None,
            });
        }
        Ok(Err(error)) => {
            tracing::warn!(%error, "client version check failed");
            set_failed(&state, checked_at);
        }
        Err(_) => {
            tracing::warn!("client version check timed out");
            set_failed(&state, checked_at);
        }
    }
    notify(app);
}

fn set_failed(state: &AppState, checked_at: u64) {
    state.set_client_update(UpdateView {
        status: UpdateStatus::Failed,
        version: None,
        checked_at: Some(checked_at),
        error: Some("The update check could not reach Roblox.".to_string()),
    });
}
