//! Deployment lookup, download, verification and extraction for Ghoul.
//!
//! Network access sits behind the [`source::DeploymentSource`] trait so tests
//! can run without a live service. The real implementation targets the
//! endpoints documented in `docs/architecture.md`.
//!
//! # Examples
//!
//! ```
//! use ghoul_deploy::source::ClientVersion;
//! use ghoul_core::types::VersionHash;
//!
//! let upload = VersionHash::new("version-70bb79661b974de9").expect("valid hash");
//! let client = ClientVersion::new("0.750.0.7502041", upload, None);
//! assert_eq!(client.version(), "0.750.0.7502041");
//! assert_eq!(client.upload().as_str(), "version-70bb79661b974de9");
//! ```
#![forbid(unsafe_code)]

mod extract;
pub mod http;
pub mod install;
pub mod source;

pub use extract::ExtractError;
pub use http::{Endpoints, RobloxSource};
pub use install::{
    InstallError, InstallOptions, InstallProgress, InstallStage, Installation, Installer, Layout,
    NoProgress, ProgressSink,
};
pub use source::{ClientVersion, DeploymentSource, SourceError};
