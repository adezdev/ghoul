//! Process launch.

use std::ffi::OsStr;
use std::path::Path;

use crate::PlatformError;

/// Starts a client process with the given arguments.
///
/// The caller owns the child and decides whether to wait. The working
/// directory is the executable's directory.
///
/// # Errors
///
/// Returns [`PlatformError::MissingExecutable`] if the path is not a file and
/// [`PlatformError::Launch`] if the process cannot be started.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use ghoul_platform::launch_client;
///
/// let result = launch_client(Path::new("Z:/does/not/exist.exe"), &[]);
/// assert!(result.is_err());
/// ```
pub fn launch_client(
    exe: &Path,
    arguments: &[&OsStr],
) -> Result<std::process::Child, PlatformError> {
    if !exe.is_file() {
        return Err(PlatformError::MissingExecutable {
            path: exe.to_path_buf(),
        });
    }
    let mut command = std::process::Command::new(exe);
    command.args(arguments);
    if let Some(parent) = exe.parent() {
        command.current_dir(parent);
    }
    command.spawn().map_err(|source| PlatformError::Launch {
        path: exe.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::PlatformError;

    #[test]
    fn reports_a_missing_executable() {
        let result = super::launch_client(Path::new("Z:/missing/ghoul-test.exe"), &[]);
        assert!(matches!(
            result,
            Err(PlatformError::MissingExecutable { .. })
        ));
    }
}
