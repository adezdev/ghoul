//! Protocol handler and uninstall registry entries.

use std::path::Path;

use crate::PlatformError;

/// Registers the `roblox-player` protocol and the uninstall entry for the
/// current user.
///
/// No administrator rights are needed. The protocol command passes the launch
/// URI to the executable, and the uninstall entry runs it with `--uninstall`.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if a key cannot be written and
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn install(exe: &Path, version: &str, install_dir: &Path) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        registry::install(&registry::default_keys(), exe, version, install_dir)
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, version, install_dir);
        Err(PlatformError::Unsupported)
    }
}

/// Removes the protocol and uninstall entries if they point at this
/// executable.
///
/// Keys owned by another program are left in place. Installed client data is
/// not removed.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if a key cannot be removed and
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn uninstall(exe: &Path) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        registry::uninstall(&registry::default_keys(), exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Err(PlatformError::Unsupported)
    }
}

/// Returns whether the protocol handler points at this executable.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if the key cannot be read and
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn is_registered(exe: &Path) -> Result<bool, PlatformError> {
    #[cfg(windows)]
    {
        registry::is_registered(&registry::default_keys(), exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Err(PlatformError::Unsupported)
    }
}

#[cfg(windows)]
mod registry {
    use std::io::ErrorKind;
    use std::path::Path;

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use crate::PlatformError;

    const PROTOCOL_KEY: &str = r"Software\Classes\roblox-player";
    const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Ghoul";
    const PRODUCT_NAME: &str = "Ghoul";
    const PUBLISHER: &str = "adezdev";

    pub(super) struct Keys {
        pub(super) protocol: String,
        pub(super) uninstall: String,
    }

    pub(super) fn default_keys() -> Keys {
        Keys {
            protocol: PROTOCOL_KEY.to_string(),
            uninstall: UNINSTALL_KEY.to_string(),
        }
    }

    pub(super) fn install(
        keys: &Keys,
        exe: &Path,
        version: &str,
        install_dir: &Path,
    ) -> Result<(), PlatformError> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        let (protocol, _) = hkcu
            .create_subkey(&keys.protocol)
            .map_err(|source| registry_error(&keys.protocol, source))?;
        protocol
            .set_value("", &"URL:Roblox Player Protocol")
            .map_err(|source| registry_error(&keys.protocol, source))?;
        protocol
            .set_value("URL Protocol", &"")
            .map_err(|source| registry_error(&keys.protocol, source))?;

        let command_key = format!(r"{}\shell\open\command", keys.protocol);
        let (command, _) = hkcu
            .create_subkey(&command_key)
            .map_err(|source| registry_error(&command_key, source))?;
        command
            .set_value("", &protocol_command(exe))
            .map_err(|source| registry_error(&command_key, source))?;

        let (uninstall, _) = hkcu
            .create_subkey(&keys.uninstall)
            .map_err(|source| registry_error(&keys.uninstall, source))?;
        let values = [
            ("DisplayName", PRODUCT_NAME.to_string()),
            ("DisplayVersion", version.to_string()),
            ("Publisher", PUBLISHER.to_string()),
            ("InstallLocation", path_text(install_dir)),
            ("DisplayIcon", format!("{},0", path_text(exe))),
            (
                "UninstallString",
                format!("\"{}\" --uninstall", path_text(exe)),
            ),
        ];
        for (name, value) in values {
            uninstall
                .set_value(name, &value)
                .map_err(|source| registry_error(&keys.uninstall, source))?;
        }
        for name in ["NoModify", "NoRepair"] {
            uninstall
                .set_value(name, &1_u32)
                .map_err(|source| registry_error(&keys.uninstall, source))?;
        }
        Ok(())
    }

    pub(super) fn uninstall(keys: &Keys, exe: &Path) -> Result<(), PlatformError> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let command_key = format!(r"{}\shell\open\command", keys.protocol);
        match hkcu.open_subkey(&command_key) {
            Ok(command) => {
                let current: String = command.get_value("").unwrap_or_default();
                if owned_by(&current, exe) {
                    hkcu.delete_subkey_all(&keys.protocol)
                        .map_err(|source| registry_error(&keys.protocol, source))?;
                } else {
                    tracing::info!("leaving roblox-player registered to another program");
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(source) => return Err(registry_error(&command_key, source)),
        }

        match hkcu.open_subkey(&keys.uninstall) {
            Ok(uninstall) => {
                let current: String = uninstall.get_value("UninstallString").unwrap_or_default();
                if owned_by(&current, exe) {
                    hkcu.delete_subkey_all(&keys.uninstall)
                        .map_err(|source| registry_error(&keys.uninstall, source))?;
                } else {
                    tracing::info!("leaving the Ghoul uninstall entry untouched");
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(source) => return Err(registry_error(&keys.uninstall, source)),
        }
        Ok(())
    }

    pub(super) fn is_registered(keys: &Keys, exe: &Path) -> Result<bool, PlatformError> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let command_key = format!(r"{}\shell\open\command", keys.protocol);
        match hkcu.open_subkey(&command_key) {
            Ok(command) => {
                let current: String = command.get_value("").unwrap_or_default();
                Ok(owned_by(&current, exe))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(source) => Err(registry_error(&command_key, source)),
        }
    }

    fn protocol_command(exe: &Path) -> String {
        format!("\"{}\" \"%1\"", path_text(exe))
    }

    fn owned_by(command: &str, exe: &Path) -> bool {
        normalize(command).contains(&normalize(&path_text(exe)))
    }

    fn normalize(text: &str) -> String {
        text.replace('/', "\\").to_ascii_lowercase()
    }

    fn path_text(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    fn registry_error(path: &str, source: std::io::Error) -> PlatformError {
        PlatformError::Registry {
            path: path.to_string(),
            source,
        }
    }

    #[cfg(test)]
    mod tests {
        use std::sync::atomic::{AtomicU32, Ordering};

        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        use super::{Keys, install, is_registered, protocol_command, uninstall};

        struct TempKeys {
            base: String,
            keys: Keys,
        }

        impl TempKeys {
            fn new(label: &str) -> Self {
                static COUNTER: AtomicU32 = AtomicU32::new(0);
                let count = COUNTER.fetch_add(1, Ordering::Relaxed);
                let base = format!(r"Software\GhoulTest\{label}-{}-{count}", std::process::id());
                let keys = Keys {
                    protocol: format!(r"{base}\Classes\roblox-player"),
                    uninstall: format!(r"{base}\Uninstall\Ghoul"),
                };
                Self { base, keys }
            }
        }

        impl Drop for TempKeys {
            fn drop(&mut self) {
                let hkcu = RegKey::predef(HKEY_CURRENT_USER);
                if let Err(error) = hkcu.delete_subkey_all(&self.base) {
                    tracing::warn!(key = %self.base, %error, "could not remove test key");
                }
            }
        }

        #[test]
        fn installs_and_removes_entries() {
            let temp = TempKeys::new("install");
            let exe = std::path::Path::new("C:/Program Files/Ghoul/ghoul.exe");
            install(&temp.keys, exe, "0.1.0", std::path::Path::new("C:/Ghoul"))
                .expect("install entries");
            assert!(is_registered(&temp.keys, exe).expect("registered"));

            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let protocol = hkcu.open_subkey(&temp.keys.protocol).expect("protocol key");
            let label: String = protocol.get_value("").expect("label");
            assert_eq!(label, "URL:Roblox Player Protocol");
            let command_key = format!(r"{}\shell\open\command", temp.keys.protocol);
            let command = hkcu.open_subkey(&command_key).expect("command key");
            let command: String = command.get_value("").expect("command");
            assert_eq!(command, protocol_command(exe));

            let uninstall_key = hkcu
                .open_subkey(&temp.keys.uninstall)
                .expect("uninstall key");
            let name: String = uninstall_key.get_value("DisplayName").expect("name");
            assert_eq!(name, "Ghoul");
            let uninstaller: String = uninstall_key
                .get_value("UninstallString")
                .expect("uninstall string");
            assert!(uninstaller.contains("--uninstall"));

            uninstall(&temp.keys, exe).expect("remove entries");
            assert!(!is_registered(&temp.keys, exe).expect("not registered"));
            assert!(hkcu.open_subkey(&temp.keys.uninstall).is_err());
        }

        #[test]
        fn leaves_another_program_registration() {
            let temp = TempKeys::new("foreign");
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let command_key = format!(r"{}\shell\open\command", temp.keys.protocol);
            let command = hkcu.create_subkey(&command_key).expect("command key").0;
            command
                .set_value("", &"\"C:/Other/app.exe\" \"%1\"")
                .expect("command value");
            uninstall(&temp.keys, std::path::Path::new("C:/Ghoul/ghoul.exe"))
                .expect("uninstall is a no-op");
            assert!(hkcu.open_subkey(&temp.keys.protocol).is_ok());
        }

        #[test]
        fn reports_a_missing_protocol_key() {
            let temp = TempKeys::new("missing");
            let exe = std::path::Path::new("C:/Ghoul/ghoul.exe");
            assert!(!is_registered(&temp.keys, exe).expect("not registered"));
            uninstall(&temp.keys, exe).expect("a missing key is not an error");
        }
    }
}
