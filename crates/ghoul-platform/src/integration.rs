//! Protocol handler and uninstall registry entries.
//!
//! Ghoul saves the registry state it is about to change, so an uninstall can
//! put the machine back exactly as it was. The saved state also lets the Game
//! links setting register and unregister the handler without a full install.

use std::path::Path;

use crate::PlatformError;

/// Registers the `roblox-player` protocol and the uninstall entry for the
/// current user.
///
/// No administrator rights are needed. The protocol command passes the launch
/// URI to the executable, and the uninstall entry runs it with `--uninstall`.
/// The previous values of the `roblox-player` and `roblox` keys are saved in
/// `data_dir` before they change.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if a key cannot be written,
/// [`PlatformError::Snapshot`] if the saved state cannot be written and
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn install(
    exe: &Path,
    version: &str,
    install_dir: &Path,
    data_dir: &Path,
) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        registry::install(
            &registry::SystemStore,
            &registry::default_keys(),
            exe,
            version,
            install_dir,
            data_dir,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, version, install_dir, data_dir);
        Err(PlatformError::Unsupported)
    }
}

/// Restores the registry state saved by [`install`] and removes the uninstall
/// entry if it points at this executable.
///
/// A handler that another program owns is left in place. Installed client data
/// is not removed.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if a key cannot be changed,
/// [`PlatformError::Snapshot`] if the saved state cannot be read or
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn uninstall(exe: &Path, data_dir: &Path) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        registry::uninstall(
            &registry::SystemStore,
            &registry::default_keys(),
            exe,
            data_dir,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, data_dir);
        Err(PlatformError::Unsupported)
    }
}

/// Registers the `roblox-player` protocol for the current user and saves the
/// previous state.
///
/// This is the Game links setting. It changes only the protocol keys and
/// leaves the uninstall entry alone.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if a key cannot be written,
/// [`PlatformError::Snapshot`] if the saved state cannot be written and
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn register_links(exe: &Path, data_dir: &Path) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        registry::register_links(
            &registry::SystemStore,
            &registry::default_keys(),
            exe,
            data_dir,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, data_dir);
        Err(PlatformError::Unsupported)
    }
}

/// Restores the protocol keys saved by [`register_links`].
///
/// This is the Game links setting turned off. The uninstall entry stays.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if a key cannot be changed,
/// [`PlatformError::Snapshot`] if the saved state cannot be read or
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn unregister_links(exe: &Path, data_dir: &Path) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        registry::unregister_links(
            &registry::SystemStore,
            &registry::default_keys(),
            exe,
            data_dir,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, data_dir);
        Err(PlatformError::Unsupported)
    }
}

/// Enables or disables starting Ghoul when the user signs in.
///
/// The entry lives under the current user's Run key, so no administrator
/// rights are needed. Disabling removes the entry only when it points at this
/// executable.
///
/// # Errors
///
/// Returns [`PlatformError::Registry`] if the key cannot be written and
/// [`PlatformError::Unsupported`] on a non-Windows build.
pub fn set_launch_at_login(exe: &Path, enabled: bool) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        login::set_at(&login::default_key(), exe, enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, enabled);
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
        registry::is_registered(&registry::SystemStore, &registry::default_keys(), exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Err(PlatformError::Unsupported)
    }
}

#[cfg(windows)]
mod login {
    use std::io::ErrorKind;
    use std::path::Path;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    use crate::PlatformError;

    const VALUE_NAME: &str = "Ghoul";

    pub(super) fn default_key() -> String {
        r"Software\Microsoft\Windows\CurrentVersion\Run".to_string()
    }

    pub(super) fn set_at(key: &str, exe: &Path, enabled: bool) -> Result<(), PlatformError> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if enabled {
            let (run, _) = hkcu
                .create_subkey(key)
                .map_err(|source| registry_error(key, source))?;
            let command = format!("\"{}\"", exe.display());
            run.set_value(VALUE_NAME, &command)
                .map_err(|source| registry_error(key, source))?;
            return Ok(());
        }

        let run = match hkcu.open_subkey_with_flags(key, KEY_READ | KEY_WRITE) {
            Ok(run) => run,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(source) => return Err(registry_error(key, source)),
        };
        let current: String = match run.get_value(VALUE_NAME) {
            Ok(value) => value,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(source) => return Err(registry_error(key, source)),
        };
        if !owned_by(&current, exe) {
            tracing::info!("leaving a Ghoul login entry that points elsewhere");
            return Ok(());
        }
        match run.delete_value(VALUE_NAME) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(source) => Err(registry_error(key, source)),
        }
    }

    fn owned_by(command: &str, exe: &Path) -> bool {
        let quoted = format!("\"{}\"", exe.display());
        command == quoted || command.starts_with(&format!("{quoted} "))
    }

    fn registry_error(path: &str, source: std::io::Error) -> PlatformError {
        PlatformError::Registry {
            path: path.to_string(),
            source,
        }
    }

    #[cfg(test)]
    mod tests {
        use std::path::Path;
        use std::sync::atomic::{AtomicU32, Ordering};

        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        use super::{VALUE_NAME, set_at};

        struct TempKey {
            path: String,
        }

        impl TempKey {
            fn new(label: &str) -> Self {
                static COUNTER: AtomicU32 = AtomicU32::new(0);
                let count = COUNTER.fetch_add(1, Ordering::Relaxed);
                Self {
                    path: format!(
                        r"Software\GhoulTest\Run-{label}-{}-{count}",
                        std::process::id()
                    ),
                }
            }
        }

        impl Drop for TempKey {
            fn drop(&mut self) {
                let hkcu = RegKey::predef(HKEY_CURRENT_USER);
                if let Err(error) = hkcu.delete_subkey_all(&self.path) {
                    tracing::warn!(key = %self.path, %error, "could not remove test key");
                }
            }
        }

        #[test]
        fn enables_and_removes_the_entry() {
            let temp = TempKey::new("enable");
            let exe = Path::new("C:/Program Files/Ghoul/Ghoul.exe");
            set_at(&temp.path, exe, true).expect("enable");

            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let run = hkcu.open_subkey(&temp.path).expect("run key");
            let command: String = run.get_value(VALUE_NAME).expect("command");
            assert_eq!(command, "\"C:/Program Files/Ghoul/Ghoul.exe\"");

            set_at(&temp.path, exe, false).expect("disable");
            let run = hkcu.open_subkey(&temp.path).expect("run key");
            assert!(run.get_value::<String, _>(VALUE_NAME).is_err());
        }

        #[test]
        fn leaves_an_entry_that_points_elsewhere() {
            let temp = TempKey::new("foreign");
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let run = hkcu.create_subkey(&temp.path).expect("run key").0;
            let foreign = String::from("\"C:/Other/app.exe\"");
            run.set_value(VALUE_NAME, &foreign).expect("foreign value");

            set_at(&temp.path, Path::new("C:/Ghoul/Ghoul.exe"), false).expect("disable");
            let run = hkcu.open_subkey(&temp.path).expect("run key");
            let command: String = run.get_value(VALUE_NAME).expect("value stays");
            assert_eq!(command, "\"C:/Other/app.exe\"");
        }

        #[test]
        fn a_missing_key_is_not_an_error() {
            let temp = TempKey::new("missing");
            set_at(&temp.path, Path::new("C:/Ghoul/Ghoul.exe"), false).expect("no-op");
        }
    }
}

#[cfg(windows)]
mod registry {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    use std::io::ErrorKind;
    use std::path::Path;

    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, RegType};
    use winreg::{RegKey, RegValue};

    use crate::PlatformError;

    const PROTOCOL_KEY: &str = r"Software\Classes\roblox-player";
    const ROBLOX_KEY: &str = r"Software\Classes\roblox";
    const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Ghoul";
    const PRODUCT_NAME: &str = "Ghoul";
    const PUBLISHER: &str = "adezdev";
    const PROTOCOL_LABEL: &str = "URL:Roblox Player Protocol";
    const COMMAND_KEY: &str = r"shell\open\command";

    /// The file in the data directory that holds the state saved before Ghoul
    /// changed the protocol keys.
    const SNAPSHOT_FILE: &str = "handler-backup.txt";
    const SNAPSHOT_HEADER: &str = "ghoul-registry-snapshot 1";

    pub(super) struct Keys {
        pub(super) protocol: String,
        pub(super) roblox: String,
        pub(super) uninstall: String,
    }

    pub(super) fn default_keys() -> Keys {
        Keys {
            protocol: PROTOCOL_KEY.to_string(),
            roblox: ROBLOX_KEY.to_string(),
            uninstall: UNINSTALL_KEY.to_string(),
        }
    }

    /// A registry value type that Ghoul can write back unchanged.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) enum ValueKind {
        String,
        ExpandString,
        MultiString,
        Dword,
        Qword,
        Binary,
    }

    impl ValueKind {
        fn code(self) -> u8 {
            match self {
                Self::String => 0,
                Self::ExpandString => 1,
                Self::MultiString => 2,
                Self::Dword => 3,
                Self::Qword => 4,
                Self::Binary => 5,
            }
        }

        fn from_code(code: &str) -> Option<Self> {
            match code {
                "0" => Some(Self::String),
                "1" => Some(Self::ExpandString),
                "2" => Some(Self::MultiString),
                "3" => Some(Self::Dword),
                "4" => Some(Self::Qword),
                "5" => Some(Self::Binary),
                _ => None,
            }
        }

        fn from_reg_type(kind: &RegType) -> Self {
            match kind {
                RegType::REG_SZ => Self::String,
                RegType::REG_EXPAND_SZ => Self::ExpandString,
                RegType::REG_MULTI_SZ => Self::MultiString,
                RegType::REG_DWORD => Self::Dword,
                RegType::REG_QWORD => Self::Qword,
                _ => Self::Binary,
            }
        }

        fn reg_type(self) -> RegType {
            match self {
                Self::String => RegType::REG_SZ,
                Self::ExpandString => RegType::REG_EXPAND_SZ,
                Self::MultiString => RegType::REG_MULTI_SZ,
                Self::Dword => RegType::REG_DWORD,
                Self::Qword => RegType::REG_QWORD,
                Self::Binary => RegType::REG_BINARY,
            }
        }
    }

    /// One registry value with its raw bytes.
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub(super) struct Value {
        kind: ValueKind,
        bytes: Vec<u8>,
    }

    impl Value {
        fn string(text: &str) -> Self {
            Self {
                kind: ValueKind::String,
                bytes: text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            }
        }

        fn dword(value: u32) -> Self {
            Self {
                kind: ValueKind::Dword,
                bytes: value.to_le_bytes().to_vec(),
            }
        }

        fn text(&self) -> Option<String> {
            if !matches!(self.kind, ValueKind::String | ValueKind::ExpandString) {
                return None;
            }
            let units: Vec<u16> = self
                .bytes
                .chunks_exact(2)
                .filter_map(|pair| <[u8; 2]>::try_from(pair).ok())
                .map(u16::from_le_bytes)
                .collect();
            let text = String::from_utf16(&units).ok()?;
            Some(text.trim_end_matches('\0').to_string())
        }
    }

    /// One registry key with its values and subkeys.
    #[derive(Clone, Debug, Default, Eq, PartialEq)]
    pub(super) struct KeyTree {
        values: BTreeMap<String, Value>,
        keys: BTreeMap<String, KeyTree>,
    }

    impl KeyTree {
        fn value(&self, name: &str) -> Option<&Value> {
            self.values.get(name)
        }

        fn set(&mut self, path: &str, name: &str, value: Value) {
            self.key_at_mut(path).values.insert(name.to_string(), value);
        }

        fn key_at(&self, path: &str) -> Option<&Self> {
            let mut node = self;
            for part in path.split('\\').filter(|part| !part.is_empty()) {
                node = node.keys.get(part)?;
            }
            Some(node)
        }

        fn key_at_mut(&mut self, path: &str) -> &mut Self {
            let mut node = self;
            for part in path.split('\\').filter(|part| !part.is_empty()) {
                node = node.keys.entry(part.to_string()).or_default();
            }
            node
        }

        /// Returns the command value, which decides who owns the handler.
        fn handler_command(&self) -> Option<String> {
            self.key_at(COMMAND_KEY)
                .and_then(|key| key.value(""))
                .and_then(Value::text)
        }
    }

    /// The registry operations the handler lifecycle needs.
    ///
    /// Tests use an in-memory implementation so they never touch the real
    /// registry.
    pub(super) trait RegistryStore {
        /// Returns every value on a key, or `None` when the key is missing.
        fn values(&self, path: &str) -> Result<Option<BTreeMap<String, Value>>, PlatformError>;
        /// Replaces every value on a key and creates the key when needed.
        fn write_values(
            &self,
            path: &str,
            values: &BTreeMap<String, Value>,
        ) -> Result<(), PlatformError>;
        /// Returns the subkey names of a key.
        fn subkeys(&self, path: &str) -> Result<Vec<String>, PlatformError>;
        /// Removes a key and everything below it.
        fn delete_tree(&self, path: &str) -> Result<(), PlatformError>;
    }

    fn read_tree(store: &dyn RegistryStore, path: &str) -> Result<Option<KeyTree>, PlatformError> {
        let Some(values) = store.values(path)? else {
            return Ok(None);
        };
        let mut tree = KeyTree {
            values,
            keys: BTreeMap::new(),
        };
        for name in store.subkeys(path)? {
            let child_path = join(path, &name);
            if let Some(child) = read_tree(store, &child_path)? {
                tree.keys.insert(name, child);
            }
        }
        Ok(Some(tree))
    }

    fn write_tree(
        store: &dyn RegistryStore,
        path: &str,
        tree: &KeyTree,
    ) -> Result<(), PlatformError> {
        store.write_values(path, &tree.values)?;
        for (name, child) in &tree.keys {
            write_tree(store, &join(path, name), child)?;
        }
        Ok(())
    }

    fn join(path: &str, name: &str) -> String {
        format!("{path}\\{name}")
    }

    /// The per-user registry.
    pub(super) struct SystemStore;

    impl RegistryStore for SystemStore {
        fn values(&self, path: &str) -> Result<Option<BTreeMap<String, Value>>, PlatformError> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey_with_flags(path, KEY_READ) {
                Ok(key) => key,
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                Err(source) => return Err(registry_error(path, source)),
            };
            let mut values = BTreeMap::new();
            for entry in key.enum_values() {
                let (name, value) = entry.map_err(|source| registry_error(path, source))?;
                values.insert(
                    name,
                    Value {
                        kind: ValueKind::from_reg_type(&value.vtype),
                        bytes: value.bytes.into_owned(),
                    },
                );
            }
            Ok(Some(values))
        }

        fn write_values(
            &self,
            path: &str,
            values: &BTreeMap<String, Value>,
        ) -> Result<(), PlatformError> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (key, _) = hkcu
                .create_subkey(path)
                .map_err(|source| registry_error(path, source))?;
            // A restore must leave no value behind that the saved state does
            // not contain, so values that are missing are removed first.
            let existing: Vec<String> = key
                .enum_values()
                .map(|entry| entry.map(|(name, _)| name))
                .collect::<Result<_, _>>()
                .map_err(|source| registry_error(path, source))?;
            for name in existing {
                if values.contains_key(&name) {
                    continue;
                }
                match key.delete_value(&name) {
                    Ok(()) => {}
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(source) => return Err(registry_error(path, source)),
                }
            }
            for (name, value) in values {
                let raw = RegValue {
                    bytes: value.bytes.as_slice().into(),
                    vtype: value.kind.reg_type(),
                };
                key.set_raw_value(name.as_str(), &raw)
                    .map_err(|source| registry_error(path, source))?;
            }
            Ok(())
        }

        fn subkeys(&self, path: &str) -> Result<Vec<String>, PlatformError> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey_with_flags(path, KEY_READ) {
                Ok(key) => key,
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
                Err(source) => return Err(registry_error(path, source)),
            };
            key.enum_keys()
                .collect::<Result<Vec<String>, _>>()
                .map_err(|source| registry_error(path, source))
        }

        fn delete_tree(&self, path: &str) -> Result<(), PlatformError> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            match hkcu.delete_subkey_all(path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                Err(source) => Err(registry_error(path, source)),
            }
        }
    }

    type Snapshot = BTreeMap<String, Option<KeyTree>>;

    /// Registers the handler and the uninstall entry.
    pub(super) fn install(
        store: &dyn RegistryStore,
        keys: &Keys,
        exe: &Path,
        version: &str,
        install_dir: &Path,
        data_dir: &Path,
    ) -> Result<(), PlatformError> {
        let snapshot = data_dir.join(SNAPSHOT_FILE);
        save_if_missing(store, keys, &snapshot)?;
        write_links(store, &keys.protocol, exe)?;
        write_uninstall(store, &keys.uninstall, version, install_dir, exe)
    }

    /// Restores the handler state and removes the uninstall entry.
    pub(super) fn uninstall(
        store: &dyn RegistryStore,
        keys: &Keys,
        exe: &Path,
        data_dir: &Path,
    ) -> Result<(), PlatformError> {
        restore_links(store, keys, exe, data_dir)?;
        remove_uninstall(store, &keys.uninstall, exe)
    }

    /// Registers the handler for the Game links setting.
    pub(super) fn register_links(
        store: &dyn RegistryStore,
        keys: &Keys,
        exe: &Path,
        data_dir: &Path,
    ) -> Result<(), PlatformError> {
        save_if_missing(store, keys, &data_dir.join(SNAPSHOT_FILE))?;
        write_links(store, &keys.protocol, exe)
    }

    /// Restores the handler for the Game links setting.
    pub(super) fn unregister_links(
        store: &dyn RegistryStore,
        keys: &Keys,
        exe: &Path,
        data_dir: &Path,
    ) -> Result<(), PlatformError> {
        restore_links(store, keys, exe, data_dir)
    }

    /// Returns whether the handler points at this executable.
    pub(super) fn is_registered(
        store: &dyn RegistryStore,
        keys: &Keys,
        exe: &Path,
    ) -> Result<bool, PlatformError> {
        let Some(tree) = read_tree(store, &keys.protocol)? else {
            return Ok(false);
        };
        Ok(tree
            .handler_command()
            .is_some_and(|command| owned_by(&command, exe)))
    }

    fn save_if_missing(
        store: &dyn RegistryStore,
        keys: &Keys,
        path: &Path,
    ) -> Result<(), PlatformError> {
        if path.exists() {
            // A second install must keep the values from before the first one,
            // so the saved state is never overwritten by Ghoul's own values.
            tracing::debug!(path = %path.display(), "kept the saved handler state");
            return Ok(());
        }
        let mut snapshot = Snapshot::new();
        for key in [&keys.protocol, &keys.roblox] {
            snapshot.insert(key.clone(), read_tree(store, key)?);
        }
        let text = encode_snapshot(&snapshot);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| snapshot_error(path, source))?;
        }
        let temporary = path.with_extension("tmp");
        std::fs::write(&temporary, text.as_bytes())
            .and_then(|()| std::fs::rename(&temporary, path))
            .map_err(|source| snapshot_error(path, source))?;
        Ok(())
    }

    fn restore_links(
        store: &dyn RegistryStore,
        keys: &Keys,
        exe: &Path,
        data_dir: &Path,
    ) -> Result<(), PlatformError> {
        let path = data_dir.join(SNAPSHOT_FILE);
        let Some(snapshot) = load_snapshot(&path)? else {
            tracing::debug!("no saved handler state; nothing to restore");
            return Ok(());
        };
        for (key, previous) in &snapshot {
            restore_key(store, key, previous.as_ref(), keys, exe)?;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(source) => {
                tracing::warn!(%source, path = %path.display(), "could not remove the saved handler state");
            }
        }
        Ok(())
    }

    fn restore_key(
        store: &dyn RegistryStore,
        key: &str,
        previous: Option<&KeyTree>,
        keys: &Keys,
        exe: &Path,
    ) -> Result<(), PlatformError> {
        let current = read_tree(store, key)?;
        // The tree Ghoul wrote at install time, rebuilt from the saved state.
        // Only the protocol key is written by Ghoul.
        let installed = if key == keys.protocol {
            Some(links_tree(previous, exe))
        } else {
            previous.cloned()
        };
        match (previous, current) {
            (None, None) => Ok(()),
            (None, Some(current)) => {
                if installed.as_ref() == Some(&current) {
                    store.delete_tree(key)
                } else {
                    tracing::info!(key, "kept a key that another program created");
                    Ok(())
                }
            }
            (Some(previous), None) => write_tree(store, key, previous),
            (Some(previous), Some(current)) => {
                if &current == previous {
                    return Ok(());
                }
                if installed.as_ref() == Some(&current) {
                    write_tree(store, key, previous)
                } else {
                    tracing::info!(key, "kept a handler that another program owns");
                    Ok(())
                }
            }
        }
    }

    fn links_tree(previous: Option<&KeyTree>, exe: &Path) -> KeyTree {
        let mut tree = previous.cloned().unwrap_or_default();
        tree.set("", "", Value::string(PROTOCOL_LABEL));
        tree.set("", "URL Protocol", Value::string(""));
        tree.set(COMMAND_KEY, "", Value::string(&protocol_command(exe)));
        tree
    }

    fn write_links(store: &dyn RegistryStore, path: &str, exe: &Path) -> Result<(), PlatformError> {
        let current = read_tree(store, path)?;
        write_tree(store, path, &links_tree(current.as_ref(), exe))
    }

    fn write_uninstall(
        store: &dyn RegistryStore,
        path: &str,
        version: &str,
        install_dir: &Path,
        exe: &Path,
    ) -> Result<(), PlatformError> {
        let mut tree = read_tree(store, path)?.unwrap_or_default();
        tree.set("", "DisplayName", Value::string(PRODUCT_NAME));
        tree.set("", "DisplayVersion", Value::string(version));
        tree.set("", "Publisher", Value::string(PUBLISHER));
        tree.set(
            "",
            "InstallLocation",
            Value::string(&path_text(install_dir)),
        );
        tree.set(
            "",
            "DisplayIcon",
            Value::string(&format!("{},0", path_text(exe))),
        );
        tree.set(
            "",
            "UninstallString",
            Value::string(&format!("\"{}\" --uninstall", path_text(exe))),
        );
        for name in ["NoModify", "NoRepair"] {
            tree.set("", name, Value::dword(1));
        }
        write_tree(store, path, &tree)
    }

    fn remove_uninstall(
        store: &dyn RegistryStore,
        path: &str,
        exe: &Path,
    ) -> Result<(), PlatformError> {
        let Some(tree) = read_tree(store, path)? else {
            return Ok(());
        };
        match tree.value("UninstallString").and_then(Value::text) {
            Some(command) if owned_by(&command, exe) => store.delete_tree(path),
            Some(_) => {
                tracing::info!("leaving the Ghoul uninstall entry untouched");
                Ok(())
            }
            None => {
                tracing::info!("leaving an uninstall entry without a command");
                Ok(())
            }
        }
    }

    fn encode_snapshot(snapshot: &Snapshot) -> String {
        let mut out = String::new();
        out.push_str(SNAPSHOT_HEADER);
        out.push('\n');
        for (key, tree) in snapshot {
            match tree {
                None => {
                    let _ = writeln!(out, "key {} missing", field(key.as_bytes()));
                }
                Some(tree) => {
                    let _ = writeln!(out, "key {} present", field(key.as_bytes()));
                    encode_tree(tree, "", &mut out);
                }
            }
        }
        out
    }

    fn encode_tree(tree: &KeyTree, path: &str, out: &mut String) {
        let _ = writeln!(out, "exists {}", field(path.as_bytes()));
        for (name, value) in &tree.values {
            let _ = writeln!(
                out,
                "value {} {} {} {}",
                field(path.as_bytes()),
                value.kind.code(),
                field(name.as_bytes()),
                field(&value.bytes)
            );
        }
        for (name, child) in &tree.keys {
            let child_path = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}\\{name}")
            };
            encode_tree(child, &child_path, out);
        }
    }

    fn decode_snapshot(text: &str) -> Option<Snapshot> {
        let mut lines = text.lines();
        if lines.next() != Some(SNAPSHOT_HEADER) {
            return None;
        }
        let mut snapshot = Snapshot::new();
        let mut current_key: Option<String> = None;
        let mut present = false;
        let mut tree = KeyTree::default();
        for line in lines {
            let mut parts = line.splitn(5, ' ');
            let tag = parts.next()?;
            if tag == "key" {
                finish_key(&mut snapshot, current_key.take(), present, &mut tree);
                let key = String::from_utf8(unfield(parts.next()?)?).ok()?;
                present = match parts.next()? {
                    "present" => true,
                    "missing" => false,
                    _ => return None,
                };
                current_key = Some(key);
                continue;
            }
            if !present {
                return None;
            }
            match tag {
                "exists" => {
                    let path = String::from_utf8(unfield(parts.next()?)?).ok()?;
                    tree.key_at_mut(&path);
                }
                "value" => {
                    let path = String::from_utf8(unfield(parts.next()?)?).ok()?;
                    let kind = ValueKind::from_code(parts.next()?)?;
                    let name = String::from_utf8(unfield(parts.next()?)?).ok()?;
                    let bytes = unfield(parts.next()?)?;
                    tree.set(&path, &name, Value { kind, bytes });
                }
                _ => return None,
            }
        }
        finish_key(&mut snapshot, current_key, present, &mut tree);
        Some(snapshot)
    }

    fn finish_key(snapshot: &mut Snapshot, key: Option<String>, present: bool, tree: &mut KeyTree) {
        let Some(key) = key else {
            return;
        };
        let saved = if present {
            Some(std::mem::take(tree))
        } else {
            None
        };
        snapshot.insert(key, saved);
    }

    fn field(bytes: &[u8]) -> String {
        if bytes.is_empty() {
            return "-".to_string();
        }
        let mut text = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            text.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
            text.push(char::from_digit(u32::from(byte & 0x0f), 16).unwrap_or('0'));
        }
        text
    }

    fn unfield(text: &str) -> Option<Vec<u8>> {
        if text == "-" {
            return Some(Vec::new());
        }
        if !text.len().is_multiple_of(2) {
            return None;
        }
        let mut bytes = Vec::with_capacity(text.len() / 2);
        let mut chars = text.chars();
        while let (Some(high), Some(low)) = (chars.next(), chars.next()) {
            let pair: String = [high, low].into_iter().collect();
            bytes.push(u8::from_str_radix(&pair, 16).ok()?);
        }
        Some(bytes)
    }

    fn load_snapshot(path: &Path) -> Result<Option<Snapshot>, PlatformError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(snapshot_error(path, source)),
        };
        decode_snapshot(&text)
            .map(Some)
            .ok_or_else(|| PlatformError::MalformedSnapshot {
                path: path.to_path_buf(),
            })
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

    fn snapshot_error(path: &Path, source: std::io::Error) -> PlatformError {
        PlatformError::Snapshot {
            path: path.to_path_buf(),
            source,
        }
    }

    #[cfg(test)]
    mod tests {
        use std::collections::BTreeMap;
        use std::path::{Path, PathBuf};
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicU32, Ordering};

        use super::{
            KeyTree, Keys, RegistryStore, SNAPSHOT_FILE, Value, decode_snapshot, encode_snapshot,
            install, is_registered, protocol_command, register_links, uninstall, unregister_links,
        };

        struct TempDir {
            path: PathBuf,
        }

        impl TempDir {
            fn new(label: &str) -> Self {
                static COUNTER: AtomicU32 = AtomicU32::new(0);
                let count = COUNTER.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "ghoul-platform-{label}-{}-{count}",
                    std::process::id()
                ));
                std::fs::create_dir_all(&path).expect("temp dir");
                Self { path }
            }
        }

        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.path);
            }
        }

        fn keys() -> Keys {
            Keys {
                protocol: r"GhoulTest\Classes\roblox-player".to_string(),
                roblox: r"GhoulTest\Classes\roblox".to_string(),
                uninstall: r"GhoulTest\Uninstall\Ghoul".to_string(),
            }
        }

        fn exe() -> PathBuf {
            PathBuf::from("C:/Ghoul/Ghoul.exe")
        }

        fn other_command() -> String {
            "\"C:/Other/app.exe\" \"%1\"".to_string()
        }

        fn command_of(store: &MemoryStore, key: &str) -> Option<String> {
            store.text(&format!(r"{key}\shell\open\command"), "")
        }

        #[test]
        fn a_fresh_machine_is_restored_to_nothing() {
            let store = MemoryStore::default();
            let dir = TempDir::new("fresh");
            let keys = keys();

            install(
                &store,
                &keys,
                &exe(),
                "0.1.10",
                dir.path.as_path(),
                dir.path.as_path(),
            )
            .expect("install");

            assert!(is_registered(&store, &keys, &exe()).expect("registered"));
            assert_eq!(
                command_of(&store, &keys.protocol).as_deref(),
                Some(protocol_command(&exe()).as_str())
            );
            assert_eq!(
                store.text(&keys.uninstall, "DisplayName").as_deref(),
                Some("Ghoul")
            );
            assert!(dir.path.join(SNAPSHOT_FILE).exists());
            assert!(store.tree(&keys.roblox).values.is_empty());

            uninstall(&store, &keys, &exe(), dir.path.as_path()).expect("uninstall");

            assert!(store.tree(&keys.protocol).values.is_empty());
            assert!(!store.exists(&keys.protocol));
            assert!(!store.exists(&keys.roblox));
            assert!(!store.exists(&keys.uninstall));
            assert!(!dir.path.join(SNAPSHOT_FILE).exists());
        }

        #[test]
        fn an_existing_handler_is_restored_exactly() {
            let store = MemoryStore::default();
            let dir = TempDir::new("existing");
            let keys = keys();
            store.seed(&keys.protocol, "", Value::string("URL:Roblox Player"));
            store.seed(
                &format!(r"{}\shell\open\command", keys.protocol),
                "",
                Value::string(&other_command()),
            );
            store.seed(&keys.protocol, "Note", Value::string("keep me"));

            install(
                &store,
                &keys,
                &exe(),
                "0.1.10",
                dir.path.as_path(),
                dir.path.as_path(),
            )
            .expect("install");
            assert_eq!(
                command_of(&store, &keys.protocol).as_deref(),
                Some(protocol_command(&exe()).as_str())
            );

            uninstall(&store, &keys, &exe(), dir.path.as_path()).expect("uninstall");

            let tree = store.tree(&keys.protocol);
            assert_eq!(
                tree.value("").and_then(Value::text).as_deref(),
                Some("URL:Roblox Player")
            );
            assert_eq!(
                tree.value("Note").and_then(Value::text).as_deref(),
                Some("keep me")
            );
            assert_eq!(
                command_of(&store, &keys.protocol).as_deref(),
                Some(other_command().as_str())
            );
        }

        #[test]
        fn a_missing_key_is_deleted_again() {
            let store = MemoryStore::default();
            let dir = TempDir::new("missing");
            let keys = keys();
            store.seed(&keys.roblox, "URL Protocol", Value::string(""));

            install(
                &store,
                &keys,
                &exe(),
                "0.1.10",
                dir.path.as_path(),
                dir.path.as_path(),
            )
            .expect("install");
            assert!(store.exists(&keys.protocol));

            uninstall(&store, &keys, &exe(), dir.path.as_path()).expect("uninstall");

            assert!(!store.exists(&keys.protocol));
            assert_eq!(
                store
                    .tree(&keys.roblox)
                    .value("URL Protocol")
                    .and_then(Value::text)
                    .as_deref(),
                Some("")
            );
        }

        #[test]
        fn a_handler_that_another_program_took_over_is_left_alone() {
            let store = MemoryStore::default();
            let dir = TempDir::new("takeover");
            let keys = keys();
            install(
                &store,
                &keys,
                &exe(),
                "0.1.10",
                dir.path.as_path(),
                dir.path.as_path(),
            )
            .expect("install");

            store.seed(
                &format!(r"{}\shell\open\command", keys.protocol),
                "",
                Value::string(&other_command()),
            );

            uninstall(&store, &keys, &exe(), dir.path.as_path()).expect("uninstall");

            assert!(store.exists(&keys.protocol));
            assert_eq!(
                command_of(&store, &keys.protocol).as_deref(),
                Some(other_command().as_str())
            );
            assert!(!dir.path.join(SNAPSHOT_FILE).exists());
        }

        #[test]
        fn a_repeated_install_keeps_the_first_saved_state() {
            let store = MemoryStore::default();
            let dir = TempDir::new("repeat");
            let keys = keys();
            store.seed(
                &format!(r"{}\shell\open\command", keys.protocol),
                "",
                Value::string(&other_command()),
            );

            install(
                &store,
                &keys,
                &exe(),
                "0.1.10",
                dir.path.as_path(),
                dir.path.as_path(),
            )
            .expect("first install");
            install(
                &store,
                &keys,
                &exe(),
                "0.1.11",
                dir.path.as_path(),
                dir.path.as_path(),
            )
            .expect("second install");
            assert_eq!(
                store.text(&keys.uninstall, "DisplayVersion").as_deref(),
                Some("0.1.11")
            );

            uninstall(&store, &keys, &exe(), dir.path.as_path()).expect("uninstall");

            assert_eq!(
                command_of(&store, &keys.protocol).as_deref(),
                Some(other_command().as_str())
            );
        }

        #[test]
        fn the_links_toggle_saves_and_restores_without_an_install() {
            let store = MemoryStore::default();
            let dir = TempDir::new("toggle");
            let keys = keys();
            store.seed(
                &format!(r"{}\shell\open\command", keys.protocol),
                "",
                Value::string(&other_command()),
            );

            register_links(&store, &keys, &exe(), dir.path.as_path()).expect("register links");
            assert!(is_registered(&store, &keys, &exe()).expect("registered"));
            assert!(!store.exists(&keys.uninstall));

            unregister_links(&store, &keys, &exe(), dir.path.as_path()).expect("unregister links");
            assert_eq!(
                command_of(&store, &keys.protocol).as_deref(),
                Some(other_command().as_str())
            );
            assert!(!store.exists(&keys.uninstall));
        }

        #[test]
        fn the_saved_state_round_trips() {
            let mut tree = KeyTree::default();
            tree.set("", "", Value::string("URL:Roblox Player"));
            tree.set("", "Count", Value::dword(3));
            tree.set(
                r"shell\open\command",
                "",
                Value::string(&protocol_command(Path::new("C:/Ghoul/Ghoul.exe"))),
            );
            let mut snapshot = BTreeMap::new();
            snapshot.insert("one".to_string(), Some(tree.clone()));
            snapshot.insert("two".to_string(), None);

            let text = encode_snapshot(&snapshot);
            let decoded = decode_snapshot(&text).expect("snapshot decodes");
            assert_eq!(decoded, snapshot);
        }

        #[test]
        fn the_memory_store_keeps_subtrees_apart() {
            let store = MemoryStore::default();
            store.seed("a", "one", Value::string("1"));
            store.seed("a\\b", "two", Value::string("2"));
            store.seed("ab", "three", Value::string("3"));

            assert_eq!(store.subkeys("a").expect("subkeys"), vec!["b".to_string()]);
            store.delete_tree("a").expect("delete");
            assert!(!store.exists("a"));
            assert!(!store.exists("a\\b"));
            assert!(store.exists("ab"));
        }

        /// An in-memory registry that never touches the real one.
        #[derive(Default)]
        struct MemoryStore {
            keys: Mutex<BTreeMap<String, BTreeMap<String, Value>>>,
        }

        impl MemoryStore {
            fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, BTreeMap<String, Value>>> {
                self.keys.lock().expect("store lock")
            }

            fn seed(&self, path: &str, name: &str, value: Value) {
                self.lock()
                    .entry(path.to_string())
                    .or_default()
                    .insert(name.to_string(), value);
            }

            fn tree(&self, path: &str) -> KeyTree {
                self.lock()
                    .get(path)
                    .map(|values| KeyTree {
                        values: values.clone(),
                        keys: BTreeMap::new(),
                    })
                    .unwrap_or_default()
            }

            fn text(&self, path: &str, name: &str) -> Option<String> {
                self.lock()
                    .get(path)
                    .and_then(|values| values.get(name))
                    .and_then(Value::text)
            }

            fn exists(&self, path: &str) -> bool {
                self.lock().contains_key(path)
            }
        }

        impl RegistryStore for MemoryStore {
            fn values(
                &self,
                path: &str,
            ) -> Result<Option<BTreeMap<String, Value>>, crate::PlatformError> {
                let keys = self.lock();
                if let Some(values) = keys.get(path) {
                    return Ok(Some(values.clone()));
                }
                // A path that only holds subkeys still exists, as it does in
                // the real registry.
                let prefix = format!("{path}\\");
                if keys.keys().any(|key| key.starts_with(&prefix)) {
                    return Ok(Some(BTreeMap::new()));
                }
                Ok(None)
            }

            fn write_values(
                &self,
                path: &str,
                values: &BTreeMap<String, Value>,
            ) -> Result<(), crate::PlatformError> {
                self.lock().insert(path.to_string(), values.clone());
                Ok(())
            }

            fn subkeys(&self, path: &str) -> Result<Vec<String>, crate::PlatformError> {
                let prefix = format!("{path}\\");
                let keys = self.lock();
                let mut names: Vec<String> = Vec::new();
                for key in keys.keys() {
                    if let Some(rest) = key.strip_prefix(&prefix)
                        && let Some(name) = rest.split('\\').next()
                        && !names.iter().any(|existing| existing == name)
                    {
                        names.push(name.to_string());
                    }
                }
                Ok(names)
            }

            fn delete_tree(&self, path: &str) -> Result<(), crate::PlatformError> {
                let prefix = format!("{path}\\");
                self.lock()
                    .retain(|key, _| key != path && !key.starts_with(&prefix));
                Ok(())
            }
        }
    }
}
