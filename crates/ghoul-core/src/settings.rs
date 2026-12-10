//! Versioned user settings.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::types::Channel;

/// Current settings schema version.
pub const SETTINGS_VERSION: u32 = 3;

/// User settings, stored as TOML.
///
/// Fields that are absent in the file take their default value. Unknown fields
/// are rejected so that a typo does not silently change behavior.
///
/// # Examples
///
/// ```
/// use ghoul_core::settings::Settings;
///
/// let settings = Settings::from_toml("presence = true\n").expect("valid settings");
/// assert!(settings.presence_enabled());
/// assert_eq!(settings.channel().as_str(), "LIVE");
/// ```
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default = "current_version")]
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    install_dir: Option<PathBuf>,
    #[serde(default)]
    channel: Channel,
    #[serde(default)]
    presence: bool,
    #[serde(default = "enabled")]
    activity: bool,
    #[serde(default)]
    startup: Startup,
    #[serde(default)]
    appearance: Appearance,
}

/// The color theme selected by the user.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreference {
    /// Follow the Windows setting.
    #[default]
    System,
    /// Always use the light theme.
    Light,
    /// Always use the dark theme.
    Dark,
    /// Use the high contrast theme.
    HighContrast,
}

/// The row density selected by the user.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    /// Tight rows for more content.
    #[default]
    Compact,
    /// Standard Fluent row heights.
    Comfortable,
}

/// The accent color selected by the user.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccentPreference {
    /// Use the fixed Ghoul accent.
    #[default]
    Ghoul,
    /// Follow the Windows accent color.
    Windows,
}

/// The default navigation rail state.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RailPreference {
    /// Show labels beside the rail icons.
    #[default]
    Expanded,
    /// Show icons only.
    Collapsed,
}

/// Visual preferences for the desktop app.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    theme: ThemePreference,
    density: Density,
    accent: AccentPreference,
    rail: RailPreference,
}

impl Appearance {
    /// Creates an appearance preference.
    pub fn new(
        theme: ThemePreference,
        density: Density,
        accent: AccentPreference,
        rail: RailPreference,
    ) -> Self {
        Self {
            theme,
            density,
            accent,
            rail,
        }
    }

    /// Returns the color theme.
    pub fn theme(&self) -> ThemePreference {
        self.theme
    }

    /// Returns the row density.
    pub fn density(&self) -> Density {
        self.density
    }

    /// Returns the accent source.
    pub fn accent(&self) -> AccentPreference {
        self.accent
    }

    /// Returns the navigation rail state.
    pub fn rail(&self) -> RailPreference {
        self.rail
    }
}

/// Startup behavior for the desktop app.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Startup {
    launch_at_login: bool,
    start_in_tray: bool,
}

impl Startup {
    /// Creates a startup configuration.
    pub fn new(launch_at_login: bool, start_in_tray: bool) -> Self {
        Self {
            launch_at_login,
            start_in_tray,
        }
    }

    /// Returns whether Ghoul starts when the user signs in.
    pub fn launch_at_login(&self) -> bool {
        self.launch_at_login
    }

    /// Returns whether a normal start shows only the tray icon.
    pub fn start_in_tray(&self) -> bool {
        self.start_in_tray
    }
}

const fn current_version() -> u32 {
    SETTINGS_VERSION
}

const fn enabled() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_VERSION,
            install_dir: None,
            channel: Channel::live(),
            presence: false,
            activity: true,
            startup: Startup::default(),
            appearance: Appearance::default(),
        }
    }
}

impl Settings {
    /// Returns the schema version this value was loaded from.
    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Returns the custom install directory, or `None` for the default.
    pub fn install_dir(&self) -> Option<&Path> {
        self.install_dir.as_deref()
    }

    /// Sets the custom install directory.
    pub fn set_install_dir(&mut self, dir: Option<PathBuf>) {
        self.install_dir = dir;
    }

    /// Returns the update channel.
    pub fn channel(&self) -> &Channel {
        &self.channel
    }

    /// Sets the update channel.
    pub fn set_channel(&mut self, channel: Channel) {
        self.channel = channel;
    }

    /// Returns whether Discord presence is enabled.
    pub fn presence_enabled(&self) -> bool {
        self.presence
    }

    /// Enables or disables Discord presence.
    pub fn set_presence(&mut self, enabled: bool) {
        self.presence = enabled;
    }

    /// Returns whether game activity tracking is enabled.
    pub fn activity_enabled(&self) -> bool {
        self.activity
    }

    /// Enables or disables game activity tracking.
    pub fn set_activity(&mut self, enabled: bool) {
        self.activity = enabled;
    }

    /// Returns the visual preferences.
    pub fn appearance(&self) -> Appearance {
        self.appearance
    }

    /// Replaces the visual preferences.
    pub fn set_appearance(&mut self, appearance: Appearance) {
        self.appearance = appearance;
    }

    /// Returns the startup configuration.
    pub fn startup(&self) -> &Startup {
        &self.startup
    }

    /// Replaces the startup configuration.
    pub fn set_startup(&mut self, startup: Startup) {
        self.startup = startup;
    }

    /// Parses settings from TOML and applies migrations.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError`] if the text is not valid TOML, contains
    /// unknown fields, or has a version this build does not support.
    ///
    /// # Examples
    ///
    /// ```
    /// # use ghoul_core::settings::Settings;
    /// let settings = Settings::from_toml("schema_version = 1\nchannel = \"zcanary\"\n").expect("valid");
    /// assert_eq!(settings.channel().as_str(), "zcanary");
    /// assert!(Settings::from_toml("schema_version = 99\n").is_err());
    /// ```
    pub fn from_toml(text: &str) -> Result<Self, SettingsError> {
        let value: toml::Value = toml::from_str(text)?;
        match value
            .get("schema_version")
            .and_then(toml::Value::as_integer)
        {
            None => {
                let is_legacy = value.as_table().is_some_and(|table| {
                    table.contains_key("install_path")
                        || table.contains_key("discord_presence")
                        || table.contains_key("launch_on_startup")
                });
                if is_legacy {
                    let legacy: LegacySettings = toml::from_str(text)?;
                    Ok(Self::from(legacy))
                } else {
                    Ok(toml::from_str(text)?)
                }
            }
            Some(version) => {
                let version =
                    u32::try_from(version).map_err(|_| SettingsError::MalformedVersion)?;
                match version {
                    0 => {
                        let legacy: LegacySettings = toml::from_str(text)?;
                        Ok(Self::from(legacy))
                    }
                    1..=3 => {
                        let mut settings: Self = toml::from_str(text)?;
                        settings.schema_version = SETTINGS_VERSION;
                        Ok(settings)
                    }
                    version => Err(SettingsError::NewerVersion {
                        version,
                        supported: SETTINGS_VERSION,
                    }),
                }
            }
        }
    }

    /// Serializes settings to TOML.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError`] if the value cannot be represented as TOML.
    pub fn to_toml(&self) -> Result<String, SettingsError> {
        Ok(toml::to_string(self)?)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacySettings {
    #[serde(default, rename = "schema_version")]
    _schema_version: Option<u32>,
    #[serde(default)]
    install_path: Option<PathBuf>,
    #[serde(default)]
    channel: Channel,
    #[serde(default)]
    discord_presence: bool,
    #[serde(default)]
    launch_on_startup: bool,
}

impl From<LegacySettings> for Settings {
    fn from(legacy: LegacySettings) -> Self {
        Self {
            schema_version: SETTINGS_VERSION,
            install_dir: legacy.install_path,
            channel: legacy.channel,
            presence: legacy.discord_presence,
            activity: true,
            startup: Startup {
                launch_at_login: legacy.launch_on_startup,
                start_in_tray: false,
            },
            appearance: Appearance::default(),
        }
    }
}

/// Error returned when settings are invalid.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SettingsError {
    /// The text is not valid settings TOML.
    #[error("settings are not valid TOML: {0}")]
    Parse(#[from] toml::de::Error),
    /// The settings could not be serialized.
    #[error("settings could not be serialized: {0}")]
    Serialize(#[from] toml::ser::Error),
    /// The schema version is newer than this build.
    #[error("settings version {version} is newer than supported version {supported}")]
    NewerVersion {
        /// The version in the file.
        version: u32,
        /// The newest supported version.
        supported: u32,
    },
    /// The schema version is not a non-negative integer.
    #[error("settings schema version is not a valid number")]
    MalformedVersion,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        AccentPreference, Appearance, Density, RailPreference, SETTINGS_VERSION, Settings,
        SettingsError, Startup, ThemePreference,
    };

    #[test]
    fn defaults_keep_presence_off() {
        let settings = Settings::default();
        assert_eq!(settings.schema_version(), SETTINGS_VERSION);
        assert!(!settings.presence_enabled());
        assert_eq!(settings.channel().as_str(), "LIVE");
        assert!(settings.install_dir().is_none());
    }

    #[test]
    fn round_trips_through_toml() {
        let mut settings = Settings::default();
        settings.set_install_dir(Some(PathBuf::from("D:/Games/Ghoul")));
        settings.set_presence(true);
        settings.set_startup(Startup::new(true, true));
        settings.set_appearance(Appearance::new(
            ThemePreference::HighContrast,
            Density::Comfortable,
            AccentPreference::Windows,
            RailPreference::Collapsed,
        ));
        let text = settings.to_toml().expect("settings serialize");
        let parsed = Settings::from_toml(&text).expect("settings parse");
        assert_eq!(parsed, settings);
    }

    #[test]
    fn version_one_gains_defaults() {
        let old = "schema_version = 1\nchannel = 'LIVE'\npresence = true\n";
        let settings = Settings::from_toml(old).expect("version one parses");
        assert_eq!(settings.schema_version(), SETTINGS_VERSION);
        assert!(settings.presence_enabled());
        assert!(settings.activity_enabled());
        assert_eq!(settings.appearance(), Appearance::default());
        assert_eq!(settings.appearance().accent(), AccentPreference::Ghoul);
        assert_eq!(settings.appearance().rail(), RailPreference::Expanded);
    }

    #[test]
    fn version_two_gains_accent_and_rail_defaults() {
        let old = "schema_version = 2\n\n[appearance]\ntheme = 'dark'\ndensity = 'comfortable'\n";
        let settings = Settings::from_toml(old).expect("version two parses");
        assert_eq!(settings.schema_version(), SETTINGS_VERSION);
        assert_eq!(settings.appearance().theme(), ThemePreference::Dark);
        assert_eq!(settings.appearance().density(), Density::Comfortable);
        assert_eq!(settings.appearance().accent(), AccentPreference::Ghoul);
        assert_eq!(settings.appearance().rail(), RailPreference::Expanded);
    }

    #[test]
    fn appearance_round_trips() {
        let text =
            "theme = 'light'\ndensity = 'comfortable'\naccent = 'windows'\nrail = 'collapsed'\n";
        let appearance: Appearance = toml::from_str(text).expect("appearance parses");
        assert_eq!(appearance.theme(), ThemePreference::Light);
        assert_eq!(appearance.density(), Density::Comfortable);
        assert_eq!(appearance.accent(), AccentPreference::Windows);
        assert_eq!(appearance.rail(), RailPreference::Collapsed);
    }

    #[test]
    fn migrates_the_legacy_schema() {
        let legacy = "install_path = 'D:/Ghoul'\nchannel = 'zcanary'\ndiscord_presence = true\nlaunch_on_startup = true\n";
        let settings = Settings::from_toml(legacy).expect("legacy settings parse");
        assert_eq!(settings.schema_version(), SETTINGS_VERSION);
        assert_eq!(
            settings.install_dir(),
            Some(std::path::Path::new("D:/Ghoul"))
        );
        assert_eq!(settings.channel().as_str(), "zcanary");
        assert!(settings.presence_enabled());
        assert!(settings.startup().launch_at_login());
    }

    #[test]
    fn migrates_an_explicit_version_zero() {
        let legacy = "schema_version = 0\nchannel = 'LIVE'\n";
        assert!(Settings::from_toml(legacy).is_ok());
    }

    #[test]
    fn accepts_an_unversioned_current_file() {
        let current = "presence = true\nchannel = 'zcanary'\n";
        let settings = Settings::from_toml(current).expect("current fields parse");
        assert!(settings.presence_enabled());
    }

    #[test]
    fn rejects_a_newer_schema() {
        let result = Settings::from_toml("schema_version = 4\n");
        assert!(matches!(
            result,
            Err(SettingsError::NewerVersion { version: 4, .. })
        ));
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(Settings::from_toml("unknown_setting = true\n").is_err());
    }

    #[test]
    fn rejects_legacy_unknown_fields() {
        assert!(Settings::from_toml("unknown = 1\n").is_err());
    }

    #[test]
    fn clamps_bad_channel() {
        assert!(Settings::from_toml("channel = 'bad channel'\n").is_err());
    }
}
