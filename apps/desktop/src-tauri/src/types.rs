//! Types shared with the frontend.
//!
//! The TypeScript bindings are generated from these types by `ts-rs`, so the
//! IPC contract cannot drift.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Settings and environment details shown in the settings window.
// The view mirrors independent controls; a nested struct would add no meaning.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct SettingsView {
    /// The Ghoul version.
    pub version: String,
    /// The portable data directory, or `None` in normal mode.
    pub portable_dir: Option<String>,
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
    /// Whether Ghoul starts when the user signs in.
    pub launch_at_login: bool,
    /// Whether a normal start shows only the tray icon.
    pub start_in_tray: bool,
    /// Whether this executable handles `roblox-player` links.
    pub protocol_registered: bool,
    /// The directory that holds rotated logs.
    pub logs_dir: String,
}

/// Editable settings sent by the settings window.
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
    /// Whether Ghoul starts when the user signs in.
    pub launch_at_login: bool,
    /// Whether a normal start shows only the tray icon.
    pub start_in_tray: bool,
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
    /// The client version that was started.
    pub version: String,
}
