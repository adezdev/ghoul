//! Application paths, settings and shared state.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use directories::BaseDirs;
use ghoul_activity::TailHandle;
use ghoul_core::settings::{AccentPreference, Settings, SettingsError};
use ghoul_presence::Presence;
use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;

use crate::client_files;
use crate::mode::Mode;
use crate::registration::Registry;
use crate::types::{AppView, ClientView, SessionView, UpdateStatus, UpdateView};
use crate::windows::Backdrop;

/// An error from resolving, reading or writing application state.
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
    /// The settings could not be serialized.
    #[error("settings could not be serialized: {0}")]
    Settings(#[from] SettingsError),
}

/// The directories Ghoul uses.
#[derive(Debug, Clone)]
pub(crate) struct Paths {
    data: PathBuf,
}

impl Paths {
    /// Resolves the data directory for a mode.
    pub(crate) fn discover(mode: &Mode) -> Result<Self, StateError> {
        match mode {
            Mode::Normal => {
                let base = BaseDirs::new().ok_or(StateError::NoDataDirectory)?;
                Ok(Self {
                    data: base.data_local_dir().join("Ghoul"),
                })
            }
            Mode::Portable { root } => Ok(Self { data: root.clone() }),
        }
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

/// A launch that can be retried from the launch window.
#[derive(Clone, Debug)]
pub(crate) struct LaunchRequest {
    /// The launch link, when the launch came from a game.
    pub(crate) uri: Option<String>,
    /// Whether the current version is removed before the install.
    pub(crate) repair: bool,
    /// Whether the client starts after the install.
    pub(crate) start: bool,
    /// Where the launch shows its progress.
    pub(crate) presentation: crate::launch::Presentation,
}

#[derive(Clone, Copy, Debug, Default)]
struct Session {
    running: bool,
    started_at: Option<u64>,
    in_game: bool,
    place_id: Option<u64>,
    managed: bool,
}

/// State shared by commands, the launch pipeline and presence.
pub(crate) struct AppState {
    pub(crate) paths: Paths,
    pub(crate) mode: Mode,
    pub(crate) registry: Arc<dyn Registry>,
    settings: Mutex<Settings>,
    pub(crate) splash_ready: Arc<Notify>,
    pub(crate) splash_ready_flag: Arc<AtomicBool>,
    pub(crate) launching: AtomicBool,
    pub(crate) presence: Mutex<Option<Presence>>,
    pub(crate) tail: Mutex<Option<TailHandle>>,
    pub(crate) last_launch: Mutex<Option<LaunchRequest>>,
    pub(crate) cancel: Mutex<Option<Arc<AtomicBool>>>,
    backdrop: Mutex<Backdrop>,
    pub(crate) app_check_running: AtomicBool,
    pub(crate) client_check_running: AtomicBool,
    session: Mutex<Session>,
    client_update: Mutex<UpdateView>,
    app_update: Mutex<UpdateView>,
}

impl AppState {
    /// Creates the state for a running application.
    pub(crate) fn new(
        paths: Paths,
        settings: Settings,
        mode: Mode,
        registry: Arc<dyn Registry>,
    ) -> Self {
        Self {
            paths,
            mode,
            registry,
            settings: Mutex::new(settings),
            splash_ready: Arc::new(Notify::new()),
            splash_ready_flag: Arc::new(AtomicBool::new(false)),
            launching: AtomicBool::new(false),
            presence: Mutex::new(None),
            tail: Mutex::new(None),
            last_launch: Mutex::new(None),
            cancel: Mutex::new(None),
            backdrop: Mutex::new(Backdrop::Opaque),
            app_check_running: AtomicBool::new(false),
            client_check_running: AtomicBool::new(false),
            session: Mutex::new(Session::default()),
            client_update: Mutex::new(UpdateView {
                status: UpdateStatus::Idle,
                ..UpdateView::default()
            }),
            app_update: Mutex::new(UpdateView {
                status: UpdateStatus::Idle,
                ..UpdateView::default()
            }),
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

    /// Replaces the current settings after a successful save.
    pub(crate) fn set_settings(&self, settings: Settings) {
        match self.settings.lock() {
            Ok(mut current) => *current = settings,
            Err(error) => tracing::warn!(%error, "settings lock is poisoned"),
        }
    }

    /// Returns the applied window backdrop.
    pub(crate) fn backdrop(&self) -> Backdrop {
        self.backdrop
            .lock()
            .map_or(Backdrop::Opaque, |backdrop| *backdrop)
    }

    /// Records the applied window backdrop.
    pub(crate) fn set_backdrop(&self, backdrop: Backdrop) {
        match self.backdrop.lock() {
            Ok(mut current) => *current = backdrop,
            Err(error) => tracing::warn!(%error, "backdrop lock is poisoned"),
        }
    }

    /// Returns the effective install directory.
    pub(crate) fn install_root(&self) -> PathBuf {
        self.settings()
            .install_dir()
            .map_or_else(|| self.paths.data().to_path_buf(), Path::to_path_buf)
    }

    /// Returns the current session.
    pub(crate) fn session_view(&self) -> SessionView {
        let session = self.session.lock().map_or_else(
            |error| {
                tracing::warn!(%error, "session lock is poisoned");
                Session::default()
            },
            |session| *session,
        );
        SessionView {
            running: session.running,
            started_at: session.started_at,
            in_game: session.in_game,
            place_id: session.place_id,
        }
    }

    /// Marks the start of a client launched by Ghoul.
    pub(crate) fn session_started(&self) {
        let now = client_files::now_millis();
        match self.session.lock() {
            Ok(mut session) => {
                *session = Session {
                    running: true,
                    started_at: Some(now),
                    in_game: false,
                    place_id: None,
                    managed: true,
                };
            }
            Err(error) => tracing::warn!(%error, "session lock is poisoned"),
        }
    }

    /// Marks the end of the client process.
    pub(crate) fn session_ended(&self) {
        match self.session.lock() {
            Ok(mut session) => *session = Session::default(),
            Err(error) => tracing::warn!(%error, "session lock is poisoned"),
        }
    }

    /// Applies a place change from the client log.
    pub(crate) fn session_place(&self, place: Option<u64>) {
        let now = client_files::now_millis();
        match self.session.lock() {
            Ok(mut session) => {
                if let Some(place) = place {
                    if !session.running {
                        session.running = true;
                        session.started_at = Some(now);
                        session.managed = false;
                    }
                    session.in_game = true;
                    session.place_id = Some(place);
                } else {
                    session.in_game = false;
                    session.place_id = None;
                    if !session.managed {
                        session.running = false;
                        session.started_at = None;
                    }
                }
            }
            Err(error) => tracing::warn!(%error, "session lock is poisoned"),
        }
    }

    /// Replaces the client update state.
    pub(crate) fn set_client_update(&self, update: UpdateView) {
        match self.client_update.lock() {
            Ok(mut current) => *current = update,
            Err(error) => tracing::warn!(%error, "client update lock is poisoned"),
        }
    }

    /// Returns the client update state.
    pub(crate) fn client_update(&self) -> UpdateView {
        self.client_update.lock().map_or_else(
            |error| {
                tracing::warn!(%error, "client update lock is poisoned");
                UpdateView::default()
            },
            |update| update.clone(),
        )
    }

    /// Replaces the application update state.
    pub(crate) fn set_app_update(&self, update: UpdateView) {
        match self.app_update.lock() {
            Ok(mut current) => *current = update,
            Err(error) => tracing::warn!(%error, "app update lock is poisoned"),
        }
    }

    /// Returns the application update state.
    pub(crate) fn app_update(&self) -> UpdateView {
        self.app_update.lock().map_or_else(
            |error| {
                tracing::warn!(%error, "app update lock is poisoned");
                UpdateView::default()
            },
            |update| update.clone(),
        )
    }

    /// Builds the main window state.
    pub(crate) fn view(&self) -> AppView {
        let settings = self.settings();
        let install_dir = settings
            .install_dir()
            .map_or_else(|| self.paths.data().to_path_buf(), Path::to_path_buf);
        let registered =
            std::env::current_exe().is_ok_and(|exe| match self.registry.registered(&exe) {
                Ok(registered) => registered,
                Err(error) => {
                    tracing::debug!(%error, "could not read the protocol registration");
                    false
                }
            });
        let presence_available = crate::presence::available();
        let appearance = settings.appearance();
        let accent = match appearance.accent() {
            AccentPreference::Ghoul => "#63C7E8".to_string(),
            AccentPreference::Windows => {
                ghoul_platform::appearance::accent_color().unwrap_or_else(|| "#63C7E8".to_string())
            }
        };
        let current = client_files::current_install(&self.install_root());
        AppView {
            version: env!("CARGO_PKG_VERSION").to_string(),
            portable_dir: self.mode.root().map(|root| root.display().to_string()),
            portable: self.mode.is_portable(),
            channel: settings.channel().as_str().to_string(),
            install_dir: install_dir.display().to_string(),
            default_install_dir: self.paths.data().display().to_string(),
            install_dir_is_custom: settings.install_dir().is_some(),
            presence: settings.presence_enabled() && presence_available,
            presence_available,
            activity: settings.activity_enabled(),
            launch_at_login: settings.startup().launch_at_login() && !self.mode.is_portable(),
            start_in_tray: settings.startup().start_in_tray(),
            protocol_registered: registered,
            logs_dir: self.paths.logs_dir().display().to_string(),
            theme: appearance.theme(),
            density: appearance.density(),
            accent_preference: appearance.accent(),
            accent,
            rail: appearance.rail(),
            backdrop: self.backdrop().as_str().to_string(),
            mica: self.backdrop() != Backdrop::Opaque,
            client: ClientView {
                installed_version: current.as_ref().map(|entry| entry.version.clone()),
                installed_hash: current.map(|entry| entry.hash),
            },
            session: self.session_view(),
            update: self.client_update(),
            app_update: self.app_update(),
        }
    }
}

/// Tells every open window that the application state changed.
pub(crate) fn notify(app: &AppHandle) {
    if let Err(error) = app.emit("app:changed", ()) {
        tracing::debug!(%error, "could not send a state change");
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

/// Writes settings atomically through a temporary file.
///
/// # Errors
///
/// Returns [`StateError`] if the settings cannot be serialized or the file
/// cannot be written and renamed.
pub(crate) fn save_settings(path: &Path, settings: &Settings) -> Result<(), StateError> {
    let text = settings.to_toml()?;
    let temporary = path.with_extension("toml.tmp");
    let mut file = fs::File::create(&temporary).map_err(|source| StateError::Io {
        path: temporary.clone(),
        source,
    })?;
    file.write_all(text.as_bytes())
        .map_err(|source| StateError::Io {
            path: temporary.clone(),
            source,
        })?;
    file.sync_all().map_err(|source| StateError::Io {
        path: temporary.clone(),
        source,
    })?;
    fs::rename(&temporary, path).map_err(|source| StateError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ghoul_core::settings::{
        AccentPreference, Appearance, Density, RailPreference, Settings, ThemePreference,
    };
    use ghoul_core::types::Channel;

    use super::{Paths, load_settings, save_settings};
    use crate::mode::Mode;

    #[test]
    fn portable_paths_stay_under_the_root() {
        let dir = tempfile::tempdir().expect("temp dir");
        let paths = Paths::discover(&Mode::Portable {
            root: dir.path().to_path_buf(),
        })
        .expect("portable paths");
        assert_eq!(paths.data(), dir.path());
        assert_eq!(paths.logs_dir(), dir.path().join("logs"));
        assert_eq!(paths.settings_file(), dir.path().join("settings.toml"));
    }

    #[test]
    fn normal_paths_end_with_ghoul() {
        let Ok(paths) = Paths::discover(&Mode::Normal) else {
            return;
        };
        assert_eq!(
            paths.data().file_name(),
            Some(std::ffi::OsStr::new("Ghoul"))
        );
        assert!(paths.logs_dir().ends_with("Ghoul/logs"));
    }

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

    #[test]
    fn saves_and_replaces_settings() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("settings.toml");
        let mut settings = Settings::default();
        settings.set_channel(Channel::new("zcanary").expect("channel"));
        settings.set_install_dir(Some(PathBuf::from("D:/Ghoul")));
        settings.set_presence(true);
        settings.set_appearance(Appearance::new(
            ThemePreference::Dark,
            Density::Comfortable,
            AccentPreference::Windows,
            RailPreference::Collapsed,
        ));
        save_settings(&path, &settings).expect("first save");

        let loaded = load_settings(&path);
        assert_eq!(loaded, settings);
        assert!(!path.with_extension("toml.tmp").exists());

        settings.set_presence(false);
        save_settings(&path, &settings).expect("second save");
        assert!(!load_settings(&path).presence_enabled());
    }

    #[test]
    fn reports_a_missing_directory() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("missing").join("settings.toml");
        assert!(save_settings(&path, &Settings::default()).is_err());
    }
}
