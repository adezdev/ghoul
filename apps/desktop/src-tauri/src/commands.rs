//! Commands called by the webview.
//!
// Tauri injects command arguments by value; a reference is not a command
// parameter type.
#![allow(clippy::needless_pass_by_value)]

use std::sync::atomic::Ordering;

use tauri::{AppHandle, State};

use crate::launch;
use crate::state::AppState;
use crate::types::AppInfo;

/// Returns the application details shown on the home screen.
#[tauri::command]
pub(crate) fn app_info(state: State<'_, AppState>) -> AppInfo {
    state.info()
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
