//! Main window, launch window and tray icon.

use std::sync::atomic::Ordering;

use ghoul_core::settings::ThemePreference;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::state::AppState;

/// Opens the home window, creating it when the webview was destroyed.
pub(crate) fn show_main(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.unminimize()?;
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Ghoul")
        .inner_size(1000.0, 680.0)
        .min_inner_size(860.0, 560.0)
        .devtools(cfg!(debug_assertions))
        .decorations(false)
        .transparent(true)
        .visible(false)
        .center()
        .build()?;
    apply_material(app);
    window.show()?;
    window.set_focus()?;
    Ok(())
}

/// Shows a fresh launch window.
pub(crate) fn show_splash(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(old) = app.get_webview_window("splash") {
        old.destroy()?;
    }
    let window = WebviewWindowBuilder::new(
        app,
        "splash",
        WebviewUrl::App("index.html?view=splash".into()),
    )
    .title("Ghoul")
    .inner_size(420.0, 244.0)
    .devtools(cfg!(debug_assertions))
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .closable(true)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(false)
    .center()
    .build()?;
    apply_material(app);
    window.show()?;
    window.set_focus()?;
    Ok(window)
}

/// Destroys the launch window if it exists.
pub(crate) fn destroy_splash(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("splash")
        && let Err(error) = window.destroy()
    {
        tracing::debug!(%error, "could not close the launch window");
    }
}

/// Adds the tray icon and its menu.
pub(crate) fn install_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Ghoul", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Ghoul")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => {
                if let Err(error) = show_main(app) {
                    tracing::warn!(%error, "could not open the home window");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && let Err(error) = show_main(tray.app_handle())
            {
                tracing::warn!(%error, "could not open the home window");
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Applies Mica or a solid fallback to every open window.
pub(crate) fn apply_material(app: &AppHandle) {
    let state = app.state::<AppState>();
    let preference = state.settings().appearance().theme();
    let dark = match preference {
        ThemePreference::System => !ghoul_platform::appearance::apps_use_light_theme(),
        ThemePreference::Light => false,
        ThemePreference::Dark | ThemePreference::HighContrast => true,
    };
    let mut active = false;
    if preference != ThemePreference::HighContrast {
        for label in ["main", "splash"] {
            if let Some(window) = app.get_webview_window(label) {
                active |= apply_mica(&window, dark);
            }
        }
    }
    state.mica.store(active, Ordering::SeqCst);
}

#[cfg(windows)]
fn apply_mica(window: &WebviewWindow, dark: bool) -> bool {
    match window_vibrancy::apply_mica(window, Some(dark)) {
        Ok(()) => true,
        Err(error) => {
            tracing::debug!(%error, "Mica is not available");
            false
        }
    }
}

#[cfg(not(windows))]
fn apply_mica(_window: &WebviewWindow, _dark: bool) -> bool {
    false
}
