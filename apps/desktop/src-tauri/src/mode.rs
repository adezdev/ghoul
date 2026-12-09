//! Normal or portable application data.
//!
//! Portable mode keeps every file under an explicit directory and avoids all
//! system integration. The flag takes precedence over the environment
//! variable.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Where Ghoul keeps its data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Mode {
    /// The per-user application data directory.
    Normal,
    /// A directory selected with `--portable` or `GHOUL_HOME`.
    Portable { root: PathBuf },
}

/// An error while resolving the data mode.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ModeError {
    /// The portable flag has no directory.
    #[error("`--portable` needs a directory")]
    MissingDirectory,
    /// The selected directory is empty.
    #[error("the portable directory is empty")]
    EmptyDirectory,
    /// The selected directory could not be made absolute.
    #[error("the portable directory `{path}` could not be resolved: {source}")]
    Resolve {
        /// The directory as given.
        path: PathBuf,
        /// The path error.
        #[source]
        source: std::io::Error,
    },
    /// A management mode is not available in portable mode.
    #[error("portable mode does not change the system protocol handler or uninstall entry")]
    ManagementDisabled,
}

impl Mode {
    /// Returns whether portable mode is active.
    pub(crate) fn is_portable(&self) -> bool {
        matches!(self, Self::Portable { .. })
    }

    /// Returns the portable directory.
    pub(crate) fn root(&self) -> Option<&Path> {
        match self {
            Self::Normal => None,
            Self::Portable { root } => Some(root),
        }
    }
}

/// Resolves the mode and removes `--portable <dir>` from the arguments.
pub(crate) fn resolve(arguments: &mut Vec<OsString>) -> Result<Mode, ModeError> {
    resolve_from(arguments, std::env::var_os("GHOUL_HOME"))
}

fn resolve_from(
    arguments: &mut Vec<OsString>,
    environment: Option<OsString>,
) -> Result<Mode, ModeError> {
    if let Some(index) = arguments.iter().position(|value| value == "--portable") {
        let value = arguments
            .get(index + 1)
            .ok_or(ModeError::MissingDirectory)?
            .clone();
        arguments.drain(index..=index + 1);
        return portable(PathBuf::from(value));
    }
    match environment {
        Some(value) if value.is_empty() => Err(ModeError::EmptyDirectory),
        Some(value) => portable(PathBuf::from(value)),
        None => Ok(Mode::Normal),
    }
}

fn portable(path: PathBuf) -> Result<Mode, ModeError> {
    if path.as_os_str().is_empty() {
        return Err(ModeError::EmptyDirectory);
    }
    let root = std::path::absolute(&path).map_err(|source| ModeError::Resolve { path, source })?;
    Ok(Mode::Portable { root })
}

/// Rejects install and uninstall modes in portable mode.
pub(crate) fn reject_management(mode: &Mode) -> Result<(), ModeError> {
    if mode.is_portable() {
        Err(ModeError::ManagementDisabled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{Mode, ModeError, reject_management, resolve_from};

    fn arguments(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn flag_wins_over_environment() {
        let flag = tempfile::tempdir().expect("temp dir").path().join("one");
        let environment = tempfile::tempdir().expect("temp dir").path().join("two");
        let mut args = vec![
            OsString::from("--portable"),
            flag.clone().into_os_string(),
            OsString::from("--install"),
        ];
        let mode =
            resolve_from(&mut args, Some(environment.into_os_string())).expect("portable mode");
        assert_eq!(mode.root(), Some(flag.as_path()));
        assert_eq!(args, arguments(&["--install"]));
    }

    #[test]
    fn environment_is_used_without_the_flag() {
        let root = tempfile::tempdir().expect("temp dir").path().join("home");
        let mut args = arguments(&[]);
        let mode =
            resolve_from(&mut args, Some(root.clone().into_os_string())).expect("portable mode");
        assert_eq!(mode.root(), Some(root.as_path()));
    }

    #[test]
    fn default_mode_is_normal() {
        let mut args = arguments(&[]);
        assert_eq!(
            resolve_from(&mut args, None).expect("normal mode"),
            Mode::Normal
        );
    }

    #[test]
    fn missing_and_empty_directories_are_rejected() {
        let mut args = arguments(&["--portable"]);
        assert!(matches!(
            resolve_from(&mut args, None),
            Err(ModeError::MissingDirectory)
        ));

        let mut args = arguments(&[]);
        assert!(matches!(
            resolve_from(&mut args, Some(OsString::new())),
            Err(ModeError::EmptyDirectory)
        ));
    }

    #[test]
    fn relative_directories_become_absolute() {
        let mut args = arguments(&["--portable", "ghoul-portable-test"]);
        let mode = resolve_from(&mut args, None).expect("portable mode");
        let root = mode.root().expect("portable root");
        assert!(root.is_absolute());
    }

    #[test]
    fn management_modes_are_rejected_only_in_portable_mode() {
        let portable = Mode::Portable {
            root: std::path::PathBuf::from("D:/Ghoul"),
        };
        assert!(matches!(
            reject_management(&portable),
            Err(ModeError::ManagementDisabled)
        ));
        assert!(reject_management(&Mode::Normal).is_ok());
    }
}
