//! Desktop shell for Ghoul.
#![forbid(unsafe_code)]

mod client_files;
mod client_update;
mod commands;
mod launch;
mod mode;
mod presence;
mod registration;
mod state;
mod types;
mod updates;
mod windows;

use std::ffi::OsString;
use std::path::Path;
use std::sync::mpsc;

use anyhow::{Context, Result};
use ghoul_core::LaunchUri;
use ghoul_platform::{InstanceGuard, forward, instance_name};
use tauri::{Manager, RunEvent};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::mode::Mode;
use crate::registration::{Registry as _, SystemRegistry};
use crate::state::{AppState, Paths, load_settings};

/// Initializes file and console logging.
///
/// Returns the guard for the non-blocking log writer. Keep it alive for the
/// life of the process.
fn init_logging(directory: &Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    if std::fs::create_dir_all(directory).is_err() {
        init_console();
        return None;
    }

    let appender = tracing_appender::rolling::daily(directory, "ghoul.log");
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
    remove_old_logs(directory);
    Some(guard)
}

fn init_console() {
    let console = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(cfg!(debug_assertions));
    tracing_subscriber::registry()
        .with(filter())
        .with(console)
        .try_init()
        .ok();
}

fn default_filter() -> String {
    let base = if cfg!(debug_assertions) {
        "debug"
    } else {
        "info"
    };
    format!("{base},hyper_util=warn,hyper=warn,reqwest=warn,tauri::manager=warn")
}

fn filter() -> tracing_subscriber::EnvFilter {
    tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_filter()))
}

fn remove_old_logs(directory: &Path) {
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
/// `--portable <dir>` or `GHOUL_HOME` keeps every file under that directory
/// and rejects the management modes.
///
/// # Errors
///
/// Returns an error when the portable directory is invalid, the registry
/// cannot be updated, another instance cannot be reached, or the desktop
/// application cannot start.
pub fn start() -> Result<()> {
    let mut arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mode = mode::resolve(&mut arguments)?;
    let paths = Paths::discover(&mode)?;
    paths.ensure()?;
    let _log_guard = init_logging(&paths.logs_dir());
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        portable = mode.is_portable(),
        "Ghoul starting"
    );

    let install = arguments.iter().any(|argument| argument == "--install");
    let uninstall = arguments.iter().any(|argument| argument == "--uninstall");
    if install || uninstall {
        mode::reject_management(&mode)?;
        return if install {
            install_mode(&paths)
        } else {
            uninstall_mode(&paths)
        };
    }

    let initial = initial_uri(&arguments);
    let name = instance_name(mode.root());
    run_gui(initial, paths, mode, &name)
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

fn install_mode(paths: &Paths) -> Result<()> {
    let exe = std::env::current_exe().context("could not find the Ghoul executable")?;
    SystemRegistry
        .register(&exe, env!("CARGO_PKG_VERSION"), paths.data(), paths.data())
        .context("could not register the protocol and uninstall entries")?;
    tracing::info!("registered the protocol handler and uninstall entry");
    Ok(())
}

fn uninstall_mode(paths: &Paths) -> Result<()> {
    let exe = std::env::current_exe().context("could not find the Ghoul executable")?;
    SystemRegistry
        .unregister(&exe, paths.data())
        .context("could not remove the registered entries")?;
    tracing::info!("removed the registered entries");
    Ok(())
}

fn run_gui(initial: Option<String>, paths: Paths, mode: Mode, name: &str) -> Result<()> {
    let Some(mut guard) =
        InstanceGuard::acquire(name).context("could not check for a running instance")?
    else {
        if let Some(uri) = initial.as_deref() {
            forward(name, uri).context("could not forward the launch link")?;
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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let settings = load_settings(&paths.settings_file());
            let start_in_tray = settings.startup().start_in_tray();
            let presence_enabled = settings.presence_enabled();
            let activity_enabled = settings.activity_enabled();
            let registry = registration::for_mode(&mode);
            if let Ok(exe) = std::env::current_exe()
                && let Err(error) = registration::apply_login(
                    &mode,
                    registry.as_ref(),
                    &exe,
                    settings.startup().launch_at_login(),
                )
            {
                tracing::warn!(%error, "could not update the sign-in entry");
            }
            app.manage(AppState::new(paths, settings, mode, registry));
            presence::apply(app.handle(), presence_enabled, activity_enabled);
            windows::install_tray(app.handle())?;

            let handle = app.handle().clone();
            let game_launch = initial.is_some();
            if let Some(uri) = initial {
                launch::start(handle.clone(), launch::Request::new(Some(uri), false, true));
            } else if !start_in_tray {
                windows::show_main(&handle)?;
            }
            updates::start(app.handle(), game_launch);
            if !game_launch {
                client_update::start(app.handle());
            }

            std::thread::spawn(move || {
                for uri in receiver {
                    launch::start(handle.clone(), launch::Request::new(Some(uri), false, true));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_view,
            commands::save_settings,
            commands::set_link_registration,
            commands::play,
            commands::cancel_launch,
            commands::retry_launch,
            commands::check_updates,
            commands::check_app_update,
            commands::installed_versions,
            commands::remove_version,
            commands::remove_old_versions,
            commands::read_log,
            commands::open_logs,
            commands::refresh_material,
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

#[cfg(test)]
mod tests {
    #[test]
    fn default_filter_quiets_dependency_noise() {
        let filter = super::default_filter();
        for target in [
            "hyper_util=warn",
            "hyper=warn",
            "reqwest=warn",
            "tauri::manager=warn",
        ] {
            assert!(filter.contains(target), "{filter} is missing {target}");
        }
        assert!(filter.starts_with(if cfg!(debug_assertions) {
            "debug"
        } else {
            "info"
        }));
    }
}
