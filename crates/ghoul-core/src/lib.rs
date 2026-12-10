//! Domain types, configuration schema and errors shared by Ghoul.
//!
//! The crate performs no I/O so that it compiles and tests on any platform.
//!
//! # Examples
//!
//! ```
//! use ghoul_core::types::{Channel, VersionHash};
//!
//! let channel = Channel::new("LIVE").expect("valid channel");
//! let version: VersionHash = "version-70bb79661b974de9".parse().expect("valid hash");
//! assert_eq!(channel.as_str(), "LIVE");
//! assert_eq!(version.as_str(), "version-70bb79661b974de9");
//! ```
#![forbid(unsafe_code)]

pub mod launch;
pub mod manifest;
pub mod settings;
pub mod types;

pub use launch::{APP_LAUNCH_URI, LaunchUri, LaunchUriError, client_arguments};
pub use manifest::{ManifestError, Package, PackageManifest, parse_manifest};
pub use settings::{Settings, SettingsError, Startup};
pub use types::{
    Channel, ChannelError, Md5Error, Md5Hash, PackageName, PackageNameError, VersionHash,
    VersionHashError,
};
