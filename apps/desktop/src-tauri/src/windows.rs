//! Main window, launch window and tray icon.

use ghoul_core::settings::ThemePreference;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::state::AppState;

/// Debug-only query for the UI fixture build. Release builds compile this out
/// and never read the environment variables.
fn fixture_query() -> String {
    #[cfg(debug_assertions)]
    {
        let mut parts = Vec::new();
        for (key, var) in [
            ("fixture", "GHOUL_UI_FIXTURE"),
            ("theme", "GHOUL_UI_THEME"),
            ("page", "GHOUL_UI_PAGE"),
        ] {
            if let Ok(value) = std::env::var(var) {
                let clean: String = value
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                    .collect();
                if !clean.is_empty() {
                    parts.push(format!("{key}={clean}"));
                }
            }
        }
        if parts.is_empty() {
            return String::new();
        }
        format!("&{}", parts.join("&"))
    }
    #[cfg(not(debug_assertions))]
    String::new()
}

/// Opens the home window, creating it when the webview was destroyed.
pub(crate) fn show_main(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(debug_assertions)]
    if std::env::var("GHOUL_UI_SPLASH").is_ok_and(|value| value == "1") {
        show_splash(app)?;
        return Ok(());
    }

    if let Some(window) = app.get_webview_window("main") {
        window.unminimize()?;
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    let fixture = fixture_query();
    let entry = if fixture.is_empty() {
        "index.html".to_string()
    } else {
        format!("index.html?{}", &fixture[1..])
    };
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(entry.into()))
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
    let fixture = fixture_query();
    let window = WebviewWindowBuilder::new(
        app,
        "splash",
        WebviewUrl::App(format!("index.html?view=splash{fixture}").into()),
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
            "open" => open_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// The backdrop applied to the windows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Backdrop {
    /// Windows 11 Mica samples the desktop wallpaper.
    Mica,
    /// Acrylic is the fallback when Mica is unavailable.
    Acrylic,
    /// A solid surface, used when both materials fail or in High contrast.
    Opaque,
}

impl Backdrop {
    /// Returns the name used in logs and the webview.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Mica => "mica",
            Self::Acrylic => "acrylic",
            Self::Opaque => "opaque",
        }
    }
}

/// Opens the home window from an event handler, off the event loop thread.
fn open_main(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = show_main(&app) {
            tracing::warn!(%error, "could not open the home window");
        }
    });
}

/// Applies Mica, Acrylic or a solid fallback to every open window.
pub(crate) fn apply_material(app: &AppHandle) {
    let state = app.state::<AppState>();
    let preference = state.settings().appearance().theme();
    let dark = match preference {
        ThemePreference::System => !ghoul_platform::appearance::apps_use_light_theme(),
        ThemePreference::Light => false,
        ThemePreference::Dark | ThemePreference::HighContrast => true,
    };
    let labels = ["main", "splash"];
    let mut reported = None;
    if preference != ThemePreference::HighContrast {
        for label in labels {
            let Some(window) = app.get_webview_window(label) else {
                continue;
            };
            let backdrop = apply_backdrop(&window, dark);
            if label == "main" || reported.is_none() {
                reported = Some(backdrop);
            }
        }
    }
    let backdrop = reported.unwrap_or(Backdrop::Opaque);
    state.set_backdrop(backdrop);
    if reported.is_some() {
        tracing::info!(
            backdrop = backdrop.as_str(),
            dark,
            "window backdrop applied"
        );
    }
}

#[cfg(windows)]
fn apply_backdrop(window: &WebviewWindow, dark: bool) -> Backdrop {
    match window_vibrancy::apply_mica(window, Some(dark)) {
        Ok(()) => Backdrop::Mica,
        Err(mica_error) => {
            tracing::warn!(%mica_error, "Mica could not be applied; trying Acrylic");
            match window_vibrancy::apply_acrylic(window, Some((18, 18, 18, 125))) {
                Ok(()) => Backdrop::Acrylic,
                Err(acrylic_error) => {
                    tracing::warn!(
                        %acrylic_error,
                        "Acrylic could not be applied; using an opaque background"
                    );
                    Backdrop::Opaque
                }
            }
        }
    }
}

#[cfg(not(windows))]
fn apply_backdrop(_window: &WebviewWindow, _dark: bool) -> Backdrop {
    Backdrop::Opaque
}
