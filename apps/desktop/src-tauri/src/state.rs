//! Application paths, settings and shared state.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use directories::BaseDirs;
use ghoul_core::settings::Settings;
use tokio::sync::Notify;

use crate::types::AppInfo;

/// An error from resolving or creating application paths.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StateError {
    /// No local application data directory is known.
    #[error("no local application data directory is available")]
    NoDataDirectory,
    /// A directory or file could not be created.
    #[error("could not create `{path}`: {source}")]
    Io {
        /// The path involved.
        path: PathBuf,
        /// The file system error.
        #[source]
        source: std::io::Error,
    },
}

/// The directories Ghoul uses.
#[derive(Debug, Clone)]
pub(crate) struct Paths {
    data: PathBuf,
}

impl Paths {
    /// Resolves the per-user data directory.
    pub(crate) fn discover() -> Result<Self, StateError> {
        let base = BaseDirs::new().ok_or(StateError::NoDataDirectory)?;
        Ok(Self {
            data: base.data_local_dir().join("Ghoul"),
        })
    }

    /// Creates the data and log directories.
    pub(crate) fn ensure(&self) -> Result<(), StateError> {
        create_dir(&self.data)?;
        create_dir(&self.logs_dir())?;
        Ok(())
    }

    /// Returns the data directory.
    pub(crate) fn data(&self) -> &Path {
        &self.data
    }

    /// Returns the log directory.
    pub(crate) fn logs_dir(&self) -> PathBuf {
        self.data.join("logs")
    }

    /// Returns the settings file.
    pub(crate) fn settings_file(&self) -> PathBuf {
        self.data.join("settings.toml")
    }
}

fn create_dir(path: &Path) -> Result<(), StateError> {
    fs::create_dir_all(path).map_err(|source| StateError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// State shared by commands and the launch pipeline.
pub(crate) struct AppState {
    pub(crate) paths: Paths,
    settings: Mutex<Settings>,
    pub(crate) splash_ready: Arc<Notify>,
    pub(crate) splash_ready_flag: Arc<AtomicBool>,
    pub(crate) launching: AtomicBool,
}

impl AppState {
    /// Creates the state for a running application.
    pub(crate) fn new(paths: Paths, settings: Settings) -> Self {
        Self {
            paths,
            settings: Mutex::new(settings),
            splash_ready: Arc::new(Notify::new()),
            splash_ready_flag: Arc::new(AtomicBool::new(false)),
            launching: AtomicBool::new(false),
        }
    }

    /// Returns a copy of the current settings.
    pub(crate) fn settings(&self) -> Settings {
        match self.settings.lock() {
            Ok(settings) => settings.clone(),
            Err(error) => {
                tracing::warn!(%error, "settings lock is poisoned; using defaults");
                Settings::default()
            }
        }
    }

    /// Builds the details for the home screen.
    pub(crate) fn info(&self) -> AppInfo {
        let settings = self.settings();
        let install_dir = settings
            .install_dir()
            .map_or_else(|| self.paths.data().to_path_buf(), Path::to_path_buf);
        let registered =
            std::env::current_exe().is_ok_and(|exe| match ghoul_platform::is_registered(&exe) {
                Ok(registered) => registered,
                Err(error) => {
                    tracing::debug!(%error, "could not read the protocol registration");
                    false
                }
            });
        AppInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            channel: settings.channel().as_str().to_string(),
            install_dir: install_dir.display().to_string(),
            presence: settings.presence_enabled(),
            protocol_registered: registered,
        }
    }
}

/// Loads settings, falling back to defaults when the file is missing or
/// invalid.
pub(crate) fn load_settings(path: &Path) -> Settings {
    match fs::read_to_string(path) {
        Ok(text) => match Settings::from_toml(&text) {
            Ok(settings) => settings,
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "settings are invalid; using defaults");
                Settings::default()
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "settings could not be read; using defaults");
            Settings::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::load_settings;

    #[test]
    fn reads_a_valid_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "channel = 'zcanary'\npresence = true\n").expect("write");
        let settings = load_settings(&path);
        assert_eq!(settings.channel().as_str(), "zcanary");
        assert!(settings.presence_enabled());
    }

    #[test]
    fn missing_and_invalid_files_fall_back() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert!(!load_settings(&dir.path().join("missing.toml")).presence_enabled());

        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "presence = maybe\n").expect("write");
        assert!(!load_settings(&path).presence_enabled());
    }
}
