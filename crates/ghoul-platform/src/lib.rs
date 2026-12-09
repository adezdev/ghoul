//! Windows integration for Ghoul: registry, single instance and process
//! launch.
//!
//! Windows API calls stay in this crate behind `cfg(windows)`. The crate still
//! compiles on other platforms, where the Windows-only operations return
//! [`PlatformError::Unsupported`].
#![deny(unsafe_op_in_unsafe_fn)]

use std::path::PathBuf;

pub mod instance;
pub mod integration;
pub mod launch;

pub use instance::{InstanceGuard, default_instance_name, forward};
pub use integration::{install, is_registered, set_launch_at_login, uninstall};
pub use launch::launch_client;

/// Error returned by a Windows integration operation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PlatformError {
    /// The platform does not support this operation.
    #[error("this build does not support Windows integration")]
    Unsupported,
    /// A Windows API call failed.
    #[error("Windows call `{call}` failed with code {code}")]
    Windows {
        /// The API function name.
        call: &'static str,
        /// The Windows error code.
        code: u32,
    },
    /// An instance name contains invalid characters.
    #[error("`{name}` is not a valid instance name")]
    InvalidName {
        /// The rejected name.
        name: String,
    },
    /// A launch URI cannot be forwarded.
    #[error("the launch URI is not valid")]
    InvalidUri,
    /// A registry operation failed.
    #[error("registry operation at `{path}` failed: {source}")]
    Registry {
        /// The registry key involved.
        path: String,
        /// The registry error.
        #[source]
        source: std::io::Error,
    },
    /// A process could not be started.
    #[error("`{path}` could not be started: {source}")]
    Launch {
        /// The executable path.
        path: PathBuf,
        /// The spawn error.
        #[source]
        source: std::io::Error,
    },
    /// The executable to launch does not exist.
    #[error("`{path}` does not exist")]
    MissingExecutable {
        /// The missing path.
        path: PathBuf,
    },
    /// The pipe server is already running.
    #[error("the pipe server is already running")]
    AlreadyListening,
    /// The pipe server thread could not start.
    #[error("could not start the pipe thread: {source}")]
    Thread {
        /// The thread error.
        #[source]
        source: std::io::Error,
    },
    /// The forwarding pipe could not be reached or written.
    #[error("could not use the pipe `{path}`: {source}")]
    Pipe {
        /// The pipe path.
        path: String,
        /// The pipe error.
        #[source]
        source: std::io::Error,
    },
}
