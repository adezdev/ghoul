//! Registry access for the desktop application.
//!
//! Portable mode uses a disabled backend, so no code path can write the real
//! registry. The trait also lets tests record calls without touching it.

use std::path::Path;
use std::sync::Arc;

use ghoul_platform::PlatformError;

use crate::mode::Mode;

/// The system integration calls the desktop application can make.
pub(crate) trait Registry: Send + Sync {
    /// Registers the protocol handler and the uninstall entry.
    fn register(
        &self,
        exe: &Path,
        version: &str,
        install_dir: &Path,
        data_dir: &Path,
    ) -> Result<(), PlatformError>;
    /// Restores the saved handler state and removes the uninstall entry.
    fn unregister(&self, exe: &Path, data_dir: &Path) -> Result<(), PlatformError>;
    /// Registers the protocol handler for the Game links setting.
    fn register_links(&self, exe: &Path, data_dir: &Path) -> Result<(), PlatformError>;
    /// Restores the protocol handler for the Game links setting.
    fn unregister_links(&self, exe: &Path, data_dir: &Path) -> Result<(), PlatformError>;
    /// Returns whether the handler points at this executable.
    fn registered(&self, exe: &Path) -> Result<bool, PlatformError>;
    /// Enables or disables the sign-in entry.
    fn set_login(&self, exe: &Path, enabled: bool) -> Result<(), PlatformError>;
}

/// The real per-user registry.
pub(crate) struct SystemRegistry;

impl Registry for SystemRegistry {
    fn register(
        &self,
        exe: &Path,
        version: &str,
        install_dir: &Path,
        data_dir: &Path,
    ) -> Result<(), PlatformError> {
        ghoul_platform::install(exe, version, install_dir, data_dir)
    }

    fn unregister(&self, exe: &Path, data_dir: &Path) -> Result<(), PlatformError> {
        ghoul_platform::uninstall(exe, data_dir)
    }

    fn register_links(&self, exe: &Path, data_dir: &Path) -> Result<(), PlatformError> {
        ghoul_platform::register_links(exe, data_dir)
    }

    fn unregister_links(&self, exe: &Path, data_dir: &Path) -> Result<(), PlatformError> {
        ghoul_platform::unregister_links(exe, data_dir)
    }

    fn registered(&self, exe: &Path) -> Result<bool, PlatformError> {
        ghoul_platform::is_registered(exe)
    }

    fn set_login(&self, exe: &Path, enabled: bool) -> Result<(), PlatformError> {
        ghoul_platform::set_launch_at_login(exe, enabled)
    }
}

/// A backend that never touches the registry.
pub(crate) struct DisabledRegistry;

impl Registry for DisabledRegistry {
    fn register(
        &self,
        _exe: &Path,
        _version: &str,
        _install_dir: &Path,
        _data_dir: &Path,
    ) -> Result<(), PlatformError> {
        Ok(())
    }

    fn unregister(&self, _exe: &Path, _data_dir: &Path) -> Result<(), PlatformError> {
        Ok(())
    }

    fn register_links(&self, _exe: &Path, _data_dir: &Path) -> Result<(), PlatformError> {
        Ok(())
    }

    fn unregister_links(&self, _exe: &Path, _data_dir: &Path) -> Result<(), PlatformError> {
        Ok(())
    }

    fn registered(&self, _exe: &Path) -> Result<bool, PlatformError> {
        Ok(false)
    }

    fn set_login(&self, _exe: &Path, _enabled: bool) -> Result<(), PlatformError> {
        Ok(())
    }
}

/// Returns the registry backend for a mode.
pub(crate) fn for_mode(mode: &Mode) -> Arc<dyn Registry> {
    if mode.is_portable() {
        Arc::new(DisabledRegistry)
    } else {
        Arc::new(SystemRegistry)
    }
}

/// Applies the sign-in setting when the mode allows system integration.
pub(crate) fn apply_login(
    mode: &Mode,
    registry: &dyn Registry,
    exe: &Path,
    enabled: bool,
) -> Result<(), PlatformError> {
    if mode.is_portable() {
        return Ok(());
    }
    registry.set_login(exe, enabled)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use ghoul_platform::PlatformError;

    use super::{DisabledRegistry, Registry, apply_login};
    use crate::mode::Mode;

    #[derive(Default)]
    struct RecordingRegistry {
        writes: AtomicUsize,
    }

    impl Registry for RecordingRegistry {
        fn register(
            &self,
            _exe: &Path,
            _version: &str,
            _install_dir: &Path,
            _data_dir: &Path,
        ) -> Result<(), PlatformError> {
            self.writes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn unregister(&self, _exe: &Path, _data_dir: &Path) -> Result<(), PlatformError> {
            self.writes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn register_links(&self, _exe: &Path, _data_dir: &Path) -> Result<(), PlatformError> {
            self.writes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn unregister_links(&self, _exe: &Path, _data_dir: &Path) -> Result<(), PlatformError> {
            self.writes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn registered(&self, _exe: &Path) -> Result<bool, PlatformError> {
            Ok(false)
        }

        fn set_login(&self, _exe: &Path, _enabled: bool) -> Result<(), PlatformError> {
            self.writes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn portable_mode_does_not_write_the_registry() {
        let portable = Mode::Portable {
            root: std::path::PathBuf::from("D:/Ghoul"),
        };
        let registry = RecordingRegistry::default();
        apply_login(&portable, &registry, Path::new("D:/Ghoul/Ghoul.exe"), true)
            .expect("portable login is a no-op");
        assert_eq!(registry.writes.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn normal_mode_writes_the_login_entry() {
        let registry = RecordingRegistry::default();
        apply_login(
            &Mode::Normal,
            &registry,
            Path::new("C:/Ghoul/Ghoul.exe"),
            true,
        )
        .expect("login entry");
        assert_eq!(registry.writes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn portable_registry_reports_no_registration() {
        let registry = DisabledRegistry;
        assert!(
            !registry
                .registered(Path::new("D:/Ghoul/Ghoul.exe"))
                .expect("disabled registry")
        );
        registry
            .register(
                Path::new("D:/Ghoul/Ghoul.exe"),
                "0.1.4",
                Path::new("D:/Ghoul"),
                Path::new("D:/Ghoul"),
            )
            .expect("disabled register");
        registry
            .register_links(Path::new("D:/Ghoul/Ghoul.exe"), Path::new("D:/Ghoul"))
            .expect("disabled link registration");
    }
}
