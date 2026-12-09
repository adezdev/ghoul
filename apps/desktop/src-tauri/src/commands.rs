//! Commands called by the webview.
//!
// Tauri injects command arguments by value; a reference is not a command
// parameter type.
#![allow(clippy::needless_pass_by_value)]

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use ghoul_core::settings::Startup;
use ghoul_core::types::Channel;
use tauri::{AppHandle, State};

use crate::launch;
use crate::presence;
use crate::state::{AppState, save_settings as write_settings};
use crate::types::{SettingsInput, SettingsView};

/// Returns the current settings and environment details.
#[tauri::command]
pub(crate) fn settings_view(state: State<'_, AppState>) -> SettingsView {
    state.view()
}

/// Validates, saves and applies settings.
///
/// # Errors
///
/// Returns a user-facing message when a value is invalid, the file cannot be
/// written, or the sign-in entry cannot be updated.
#[tauri::command]
pub(crate) fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SettingsInput,
) -> Result<SettingsView, String> {
    let channel =
        Channel::new(input.channel.trim()).map_err(|_| "Choose a valid channel.".to_string())?;
    let install_dir = match input.install_dir.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => {
            let path = PathBuf::from(text);
            if !path.is_absolute() {
                return Err(
                    "The install location must be an absolute folder path, for example D:\\Games\\Ghoul."
                        .to_string(),
                );
            }
            Some(path)
        }
        _ => None,
    };

    let available = presence::available();
    let portable = state.mode.is_portable();
    let mut settings = state.settings();
    settings.set_channel(channel);
    settings.set_install_dir(install_dir);
    settings.set_presence(input.presence && available);
    settings.set_startup(Startup::new(
        input.launch_at_login && !portable,
        input.start_in_tray,
    ));

    if let Err(error) = write_settings(&state.paths.settings_file(), &settings) {
        tracing::error!(%error, "could not save settings");
        return Err("The settings could not be saved.".to_string());
    }
    state.set_settings(settings.clone());

    let mut login_error = None;
    if !portable {
        match std::env::current_exe() {
            Ok(exe) => {
                if let Err(error) = crate::registration::apply_login(
                    &state.mode,
                    state.registry.as_ref(),
                    &exe,
                    settings.startup().launch_at_login(),
                ) {
                    tracing::warn!(%error, "could not update the sign-in entry");
                    login_error =
                        Some("Settings were saved, but the sign-in entry could not be updated.");
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not find the executable for the sign-in entry");
                login_error =
                    Some("Settings were saved, but the sign-in entry could not be updated.");
            }
        }
    }

    presence::apply(&app, settings.presence_enabled());

    if let Some(message) = login_error {
        return Err(message.to_string());
    }
    Ok(state.view())
}

/// Starts the install and launch pipeline.
#[tauri::command]
pub(crate) fn play(app: AppHandle) {
    launch::start(app, None);
}

/// Confirms that the launch window has registered its event listeners.
#[tauri::command]
pub(crate) fn splash_ready(state: State<'_, AppState>) {
    state.splash_ready_flag.store(true, Ordering::SeqCst);
    state.splash_ready.notify_one();
}

/// Quits Ghoul.
#[tauri::command]
pub(crate) fn quit(app: AppHandle) {
    app.exit(0);
}
