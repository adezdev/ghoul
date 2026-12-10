//! Windows integration for Ghoul: registry, single instance and process
//! launch.
//!
//! Windows API calls stay in this crate behind `cfg(windows)`. The crate still
//! compiles on other platforms, where the Windows-only operations return
//! [`PlatformError::Unsupported`].
#![deny(unsafe_op_in_unsafe_fn)]

use std::path::PathBuf;

pub mod appearance;
mod instance;
pub mod integration;
pub mod launch;

pub use instance::{InstanceGuard, default_instance_name, forward, instance_name};
pub use integration::{
    install, is_registered, register_links, set_launch_at_login, uninstall, unregister_links,
};
pub use launch::launch_client;

/// Shows a modal error dialog titled `title`.
///
/// Ghoul starts without a console, so startup errors are shown this way. On
/// non-Windows builds this does nothing.
pub fn error_dialog(title: &str, message: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        use windows::core::HSTRING;

        let title = HSTRING::from(title);
        let message = HSTRING::from(message);
        // SAFETY: both strings are valid for the duration of the call and a
        // null owner window is allowed.
        unsafe {
            let _ = MessageBoxW(None, &message, &title, MB_OK | MB_ICONERROR);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (title, message);
    }
}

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
    /// The saved registry state could not be read or written.
    #[error("the saved registry state at `{path}` could not be used: {source}")]
    Snapshot {
        /// The file involved.
        path: PathBuf,
        /// The file system error.
        #[source]
        source: std::io::Error,
    },
    /// The saved registry state does not have the expected format.
    #[error("the saved registry state at `{path}` is malformed")]
    MalformedSnapshot {
        /// The file involved.
        path: PathBuf,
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
