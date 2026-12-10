//! Types shared with the frontend.
//!
//! The TypeScript bindings are generated from these types by `ts-rs`, so the
//! IPC contract cannot drift.

use ghoul_core::settings::{AccentPreference, Density, RailPreference, ThemePreference};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The state of the main window.
// The view is a flat read model for the webview; a state machine would make
// the IPC contract harder to consume for no gain.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct AppView {
    /// The Ghoul version.
    pub version: String,
    /// The portable data directory, or `None` in normal mode.
    pub portable_dir: Option<String>,
    /// Whether portable mode is active.
    pub portable: bool,
    /// The configured update channel.
    pub channel: String,
    /// The effective install directory.
    pub install_dir: String,
    /// The default install directory.
    pub default_install_dir: String,
    /// Whether the install directory is a custom path.
    pub install_dir_is_custom: bool,
    /// Whether Discord presence is enabled.
    pub presence: bool,
    /// Whether this build has a usable Discord application identifier.
    pub presence_available: bool,
    /// Whether game activity tracking is enabled.
    pub activity: bool,
    /// Whether Ghoul starts when the user signs in.
    pub launch_at_login: bool,
    /// Whether a normal start shows only the tray icon.
    pub start_in_tray: bool,
    /// Whether this executable handles `roblox-player` links.
    pub protocol_registered: bool,
    /// The directory that holds rotated logs.
    pub logs_dir: String,
    /// The selected color theme.
    #[ts(type = "\"system\" | \"light\" | \"dark\" | \"high-contrast\"")]
    pub theme: ThemePreference,
    /// The selected row density.
    #[ts(type = "\"compact\" | \"comfortable\"")]
    pub density: Density,
    /// The selected accent source.
    #[ts(type = "\"ghoul\" | \"windows\"")]
    pub accent_preference: AccentPreference,
    /// The resolved accent color, for example `#63C7E8`.
    pub accent: String,
    /// The navigation rail state.
    #[ts(type = "\"expanded\" | \"collapsed\"")]
    pub rail: RailPreference,
    /// The applied window backdrop: `mica`, `acrylic` or `opaque`.
    pub backdrop: String,
    /// Whether Mica is active for this window.
    pub mica: bool,
    /// The installed client.
    pub client: ClientView,
    /// The current activity session.
    pub session: SessionView,
    /// The latest Roblox client update check.
    pub update: UpdateView,
    /// The latest Ghoul update check.
    pub app_update: UpdateView,
}

/// The installed Roblox client.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct ClientView {
    /// The installed client display version, or `None`.
    pub installed_version: Option<String>,
    /// The installed version hash, or `None`.
    pub installed_hash: Option<String>,
}

/// The current client activity session.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct SessionView {
    /// Whether a client session is tracked.
    pub running: bool,
    /// When the session started, in milliseconds since the Unix epoch.
    #[ts(type = "number | null")]
    pub started_at: Option<u64>,
    /// Whether the client is in a place.
    pub in_game: bool,
    /// The place identifier while in a game.
    #[ts(type = "number | null")]
    pub place_id: Option<u64>,
}

/// The state of an update check.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) enum UpdateStatus {
    /// No check has run in this session.
    #[default]
    Idle,
    /// A check is running.
    Checking,
    /// No application update has been published.
    Unpublished,
    /// The installed version is current.
    Current,
    /// A newer version is available.
    Available,
    /// A newer version is downloading.
    Downloading,
    /// A newer version is ready for the next start.
    Ready,
    /// The check failed.
    Failed,
}

/// One client or application update check.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct UpdateView {
    /// The check state.
    pub status: UpdateStatus,
    /// The newer version, when one is known.
    pub version: Option<String>,
    /// When the check finished, in milliseconds since the Unix epoch.
    #[ts(type = "number | null")]
    pub checked_at: Option<u64>,
    /// A short failure message.
    pub error: Option<String>,
}

/// One installed client version.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct InstalledVersion {
    /// The display version from the completion marker.
    pub version: String,
    /// The version hash and directory name.
    pub hash: String,
    /// The channel recorded at install time.
    pub channel: Option<String>,
    /// The size of the version directory in bytes.
    #[ts(type = "number")]
    pub bytes: u64,
    /// When the version was installed, in milliseconds since the Unix epoch.
    #[ts(type = "number | null")]
    pub installed_at: Option<u64>,
    /// Whether this is the current version.
    pub current: bool,
}

/// The current Ghoul log.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct LogView {
    /// The log file path.
    pub path: String,
    /// Complete lines from the end of the file.
    pub lines: Vec<String>,
    /// Whether older lines were left out.
    pub truncated: bool,
}

/// Editable settings sent by the main window.
// The form sends one complete settings state so the backend can validate it
// as a unit; the fields stay flat to match that contract.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct SettingsInput {
    /// A custom install directory, or `null` for the default.
    pub install_dir: Option<String>,
    /// The update channel.
    pub channel: String,
    /// Whether Discord presence is enabled.
    pub presence: bool,
    /// Whether game activity tracking is enabled.
    pub activity: bool,
    /// Whether Ghoul starts when the user signs in.
    pub launch_at_login: bool,
    /// Whether a normal start shows only the tray icon.
    pub start_in_tray: bool,
    /// The selected color theme.
    #[ts(type = "\"system\" | \"light\" | \"dark\" | \"high-contrast\"")]
    pub theme: ThemePreference,
    /// The selected row density.
    #[ts(type = "\"compact\" | \"comfortable\"")]
    pub density: Density,
    /// The selected accent source.
    #[ts(type = "\"ghoul\" | \"windows\"")]
    pub accent: AccentPreference,
    /// The navigation rail state.
    #[ts(type = "\"expanded\" | \"collapsed\"")]
    pub rail: RailPreference,
}

/// A step in the launch pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) enum LaunchStage {
    /// Looking up the current client version.
    Resolving,
    /// Downloading and verifying packages.
    Downloading,
    /// Extracting packages and finishing the install.
    Finishing,
    /// Starting the client.
    Starting,
}

/// Install progress sent to the launch window.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct LaunchProgress {
    /// The current step.
    pub stage: LaunchStage,
    /// Progress from 0 to 100.
    pub percent: u8,
    /// Bytes downloaded so far.
    #[ts(type = "number")]
    pub downloaded: u64,
    /// Total download size in bytes, or zero while resolving.
    #[ts(type = "number")]
    pub total: u64,
}

/// A launch failure shown to the user.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct LaunchFailure {
    /// A short, actionable message. Details go to the log.
    pub message: String,
}

/// A completed launch.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct LaunchDone {
    /// The client version that was installed.
    pub version: String,
    /// Whether the client was started after the install.
    pub started: bool,
}
