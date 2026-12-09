//! Types shared with the frontend.
//!
//! The TypeScript bindings are generated from these types by `ts-rs`, so the
//! IPC contract cannot drift.

use serde::Serialize;
use ts_rs::TS;

/// Application details shown on the home screen.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub(crate) struct AppInfo {
    /// The Ghoul version.
    pub version: String,
    /// The configured update channel.
    pub channel: String,
    /// The directory that holds installed client versions.
    pub install_dir: String,
    /// Whether Discord presence is enabled.
    pub presence: bool,
    /// Whether this executable handles `roblox-player` links.
    pub protocol_registered: bool,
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
