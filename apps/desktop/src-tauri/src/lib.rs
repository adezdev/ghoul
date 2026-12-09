//! Desktop shell for Ghoul.
#![forbid(unsafe_code)]

mod commands;
mod launch;
mod presence;
mod state;
mod types;
mod updates;
mod windows;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc;

use anyhow::{Context, Result};
use ghoul_core::LaunchUri;
use ghoul_platform::{InstanceGuard, default_instance_name, forward};
use tauri::{Manager, RunEvent};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::state::{AppState, Paths, load_settings};

/// Initializes file and console logging.
///
/// Returns the guard for the non-blocking log writer. Keep it alive for the
/// life of the process.
pub fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let Some(directory) = log_directory() else {
        let console = tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(cfg!(debug_assertions));
        tracing_subscriber::registry()
            .with(filter())
            .with(console)
            .try_init()
            .ok();
        return None;
    };
    if std::fs::create_dir_all(&directory).is_err() {
        let console = tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(cfg!(debug_assertions));
        tracing_subscriber::registry()
            .with(filter())
            .with(console)
            .try_init()
            .ok();
        return None;
    }

    let appender = tracing_appender::rolling::daily(&directory, "ghoul.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let file = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_ansi(false);
    let console = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(cfg!(debug_assertions));
    tracing_subscriber::registry()
        .with(filter())
        .with(file)
        .with(console)
        .try_init()
        .ok();
    remove_old_logs(&directory);
    Some(guard)
}

fn filter() -> tracing_subscriber::EnvFilter {
    tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"))
}

fn log_directory() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|base| base.data_local_dir().join("Ghoul").join("logs"))
}

fn remove_old_logs(directory: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let max_age = std::time::Duration::from_secs(7 * 24 * 60 * 60);
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("ghoul.log") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        if modified.elapsed().is_ok_and(|age| age > max_age)
            && let Err(error) = std::fs::remove_file(entry.path())
        {
            tracing::debug!(%error, "could not remove an old log file");
        }
    }
}

/// Runs Ghoul in the mode selected by the command line.
///
/// `--install` registers the protocol handler and the uninstall entry,
/// `--uninstall` removes them, a launch link forwards to the running instance
/// or opens the launch window, and a plain start opens the home window.
///
/// # Errors
///
/// Returns an error when the registry cannot be updated, another instance
/// cannot be reached, or the desktop application cannot start.
pub fn start() -> Result<()> {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--install") {
        return install_mode();
    }
    if arguments.iter().any(|argument| argument == "--uninstall") {
        return uninstall_mode();
    }
    let initial = initial_uri(&arguments);
    run_gui(initial)
}

fn initial_uri(arguments: &[OsString]) -> Option<String> {
    for argument in arguments {
        let Some(text) = argument.to_str() else {
            continue;
        };
        let Some(prefix) = text.get(..14) else {
            continue;
        };
        if !prefix.eq_ignore_ascii_case("roblox-player:") {
            continue;
        }
        match LaunchUri::parse(text) {
            Ok(_) => return Some(text.to_string()),
            Err(error) => tracing::warn!(%error, "ignored an invalid launch link"),
        }
    }
    None
}

fn install_mode() -> Result<()> {
    let exe = std::env::current_exe().context("could not find the Ghoul executable")?;
    let paths = Paths::discover()?;
    paths.ensure()?;
    ghoul_platform::install(&exe, env!("CARGO_PKG_VERSION"), paths.data())
        .context("could not register the protocol and uninstall entries")?;
    tracing::info!("registered the protocol handler and uninstall entry");
    Ok(())
}

fn uninstall_mode() -> Result<()> {
    let exe = std::env::current_exe().context("could not find the Ghoul executable")?;
    ghoul_platform::uninstall(&exe).context("could not remove the registered entries")?;
    tracing::info!("removed the registered entries");
    Ok(())
}

fn run_gui(initial: Option<String>) -> Result<()> {
    let name = default_instance_name();
    let Some(mut guard) =
        InstanceGuard::acquire(&name).context("could not check for a running instance")?
    else {
        if let Some(uri) = initial.as_deref() {
            forward(&name, uri).context("could not forward the launch link")?;
        } else {
            tracing::info!("Ghoul is already running");
        }
        return Ok(());
    };

    let (sender, receiver) = mpsc::channel();
    guard
        .listen(move |uri| {
            if sender.send(uri).is_err() {
                tracing::trace!("the launch receiver is closed");
            }
        })
        .context("could not listen for launch links")?;
    let _guard = guard;

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let paths = Paths::discover()?;
            paths.ensure()?;
            let settings = load_settings(&paths.settings_file());
            let start_in_tray = settings.startup().start_in_tray();
            let presence_enabled = settings.presence_enabled();
            if let Ok(exe) = std::env::current_exe()
                && let Err(error) =
                    ghoul_platform::set_launch_at_login(&exe, settings.startup().launch_at_login())
            {
                tracing::warn!(%error, "could not update the sign-in entry");
            }
            app.manage(AppState::new(paths, settings));
            presence::apply(app.handle(), presence_enabled);
            tracing::info!(version = env!("CARGO_PKG_VERSION"), "Ghoul started");
            windows::install_tray(app.handle())?;

            let handle = app.handle().clone();
            let game_launch = initial.is_some();
            if let Some(uri) = initial {
                launch::start(handle.clone(), Some(uri));
            } else if !start_in_tray {
                windows::show_main(&handle)?;
            }
            updates::start(app.handle(), game_launch);

            std::thread::spawn(move || {
                for uri in receiver {
                    launch::start(handle.clone(), Some(uri));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings_view,
            commands::save_settings,
            commands::play,
            commands::splash_ready,
            commands::quit
        ])
        .build(tauri::generate_context!())
        .context("could not build the desktop application")?;

    app.run(|_app, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event
            && code.is_none()
        {
            api.prevent_exit();
        }
    });
    Ok(())
}
