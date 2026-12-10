//! Commands called by the webview.
//!
// Tauri injects command arguments by value; a reference is not a command
// parameter type.
#![allow(clippy::needless_pass_by_value)]

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use ghoul_core::settings::{Appearance, Startup};
use ghoul_core::types::Channel;
use tauri::{AppHandle, Emitter, State};

use crate::client_files::{self, remove_old_versions as remove_old, remove_version as remove_one};
use crate::launch::{self, Request};
use crate::presence;
use crate::state::{AppState, notify, save_settings as write_settings};
use crate::types::{AppView, InstalledVersion, LogView, SettingsInput};
use crate::windows;

/// Logs the entry and exit of an IPC command.
struct IpcLog(&'static str);

impl IpcLog {
    fn new(command: &'static str) -> Self {
        tracing::info!(command, "ipc: start");
        Self(command)
    }
}

impl Drop for IpcLog {
    fn drop(&mut self) {
        tracing::info!(command = self.0, "ipc: end");
    }
}

/// Returns the current application state.
#[tauri::command]
pub(crate) fn app_view(state: State<'_, AppState>) -> AppView {
    let _log = IpcLog::new("app_view");
    state.view()
}

/// Validates, saves and applies settings.
///
/// # Errors
///
/// Returns a user-facing message when a value is invalid, the file cannot be
/// written, or the sign-in entry cannot be updated.
#[tauri::command]
pub(crate) async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SettingsInput,
) -> Result<AppView, String> {
    let _log = IpcLog::new("save_settings");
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
    settings.set_activity(input.activity);
    settings.set_presence(input.presence && available && input.activity);
    settings.set_startup(Startup::new(
        input.launch_at_login && !portable,
        input.start_in_tray,
    ));
    settings.set_appearance(Appearance::new(
        input.theme,
        input.density,
        input.accent,
        input.rail,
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

    presence::apply(
        &app,
        settings.presence_enabled(),
        settings.activity_enabled(),
    );
    windows::apply_material(&app);
    notify(&app);

    if let Some(message) = login_error {
        return Err(message.to_string());
    }
    Ok(state.view())
}

/// Enables or disables the `roblox-player` handler for this executable.
///
/// The previous protocol keys are saved on the first change and restored when
/// the setting is turned off, so this works without a full install.
///
/// # Errors
///
/// Returns a user-facing message in portable mode or when the registry cannot
/// be changed.
#[tauri::command]
pub(crate) async fn set_link_registration(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<AppView, String> {
    let _log = IpcLog::new("set_link_registration");
    if state.mode.is_portable() {
        return Err("Portable mode leaves system integration unchanged.".to_string());
    }
    let exe = std::env::current_exe()
        .map_err(|_| "The Ghoul executable could not be found.".to_string())?;
    let data_dir = state.paths.data().to_path_buf();
    let result = if enabled {
        state.registry.register_links(&exe, &data_dir)
    } else {
        state.registry.unregister_links(&exe, &data_dir)
    };
    if let Err(error) = result {
        tracing::warn!(%error, enabled, "could not change the protocol registration");
        return Err("The game link registration could not be changed.".to_string());
    }
    notify(&app);
    Ok(state.view())
}

/// Starts the install and launch pipeline for the main window.
#[tauri::command]
pub(crate) async fn play(app: AppHandle, repair: Option<bool>, start_client: Option<bool>) {
    let _log = IpcLog::new("play");
    launch::start(
        app,
        Request::in_app(repair.unwrap_or(false), start_client.unwrap_or(true)),
    );
}

/// Stops the current launch at the next package boundary.
#[tauri::command]
pub(crate) async fn cancel_launch(app: AppHandle) {
    let _log = IpcLog::new("cancel_launch");
    launch::cancel(&app);
}

/// Starts the last launch again.
#[tauri::command]
pub(crate) async fn retry_launch(app: AppHandle) {
    let _log = IpcLog::new("retry_launch");
    launch::retry(app);
}

/// Starts a Roblox client version check.
#[tauri::command]
pub(crate) fn check_updates(app: AppHandle) {
    let _log = IpcLog::new("check_updates");
    crate::client_update::start(&app);
}

/// Starts a Ghoul update check.
#[tauri::command]
pub(crate) fn check_app_update(app: AppHandle) {
    let _log = IpcLog::new("check_app_update");
    crate::updates::check_now(&app);
}

/// Lists installed client versions.
///
/// # Errors
///
/// Returns a message when the version scan task cannot run.
#[tauri::command]
pub(crate) async fn installed_versions(
    state: State<'_, AppState>,
) -> Result<Vec<InstalledVersion>, String> {
    let _log = IpcLog::new("installed_versions");
    let root = state.install_root();
    tauri::async_runtime::spawn_blocking(move || client_files::scan_versions(&root))
        .await
        .map_err(|error| {
            tracing::warn!(%error, "version scan task failed");
            "The installed versions could not be read.".to_string()
        })
}

/// Removes one installed client version.
///
/// # Errors
///
/// Returns a user-facing message when the version cannot be removed.
#[tauri::command]
pub(crate) async fn remove_version(
    app: AppHandle,
    state: State<'_, AppState>,
    hash: String,
) -> Result<(), String> {
    let _log = IpcLog::new("remove_version");
    let root = state.install_root();
    let result = tauri::async_runtime::spawn_blocking(move || remove_one(&root, &hash)).await;
    match result {
        Ok(Ok(())) => {
            notify(&app);
            Ok(())
        }
        Ok(Err(message)) => Err(message),
        Err(error) => {
            tracing::warn!(%error, "version removal task failed");
            Err("The version could not be removed.".to_string())
        }
    }
}

/// Removes every installed client version except the newest.
///
/// # Errors
///
/// Returns a user-facing message when a version cannot be removed.
#[tauri::command]
pub(crate) async fn remove_old_versions(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let _log = IpcLog::new("remove_old_versions");
    let root = state.install_root();
    let result = tauri::async_runtime::spawn_blocking(move || remove_old(&root)).await;
    match result {
        Ok(Ok(removed)) => {
            notify(&app);
            Ok(removed)
        }
        Ok(Err(message)) => Err(message),
        Err(error) => {
            tracing::warn!(%error, "old version removal task failed");
            Err("The old versions could not be removed.".to_string())
        }
    }
}

/// Returns the end of the current application log.
///
/// # Errors
///
/// Returns a message when the log read task cannot run.
#[tauri::command]
pub(crate) async fn read_log(state: State<'_, AppState>) -> Result<LogView, String> {
    let _log = IpcLog::new("read_log");
    let directory = state.paths.logs_dir();
    tauri::async_runtime::spawn_blocking(move || client_files::read_current_log(&directory))
        .await
        .map_err(|error| {
            tracing::warn!(%error, "log read task failed");
            "The log could not be read.".to_string()
        })
}

/// Shows the main window on the logs page.
#[tauri::command]
pub(crate) async fn open_logs(app: AppHandle) {
    let _log = IpcLog::new("open_logs");
    if let Err(error) = windows::show_main(&app) {
        tracing::warn!(%error, "could not open the main window");
        return;
    }
    windows::destroy_splash(&app);
    if let Err(error) = app.emit("navigate", "logs") {
        tracing::debug!(%error, "could not send the navigation");
    }
}

/// Reapplies the system theme to both windows.
#[tauri::command]
pub(crate) async fn refresh_material(app: AppHandle) {
    let _log = IpcLog::new("refresh_material");
    windows::apply_material(&app);
    notify(&app);
}

/// Confirms that the launch window has registered its event listeners.
#[tauri::command]
pub(crate) fn splash_ready(state: State<'_, AppState>) {
    let _log = IpcLog::new("splash_ready");
    state.splash_ready_flag.store(true, Ordering::SeqCst);
    state.splash_ready.notify_one();
}

/// Quits Ghoul.
#[tauri::command]
pub(crate) fn quit(app: AppHandle) {
    let _log = IpcLog::new("quit");
    app.exit(0);
}
