//! Validated identifiers used across the pipeline.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

const CHANNEL_LIMIT: usize = 32;
const VERSION_HASH_HEX_LIMIT: usize = 64;
const PACKAGE_NAME_LIMIT: usize = 128;
const MD5_HEX_LENGTH: usize = 32;

/// A Roblox client deployment channel.
///
/// Channel names are case sensitive on the service (`LIVE` and `zcanary` are
/// different channels).
///
/// # Examples
///
/// ```
/// use ghoul_core::types::Channel;
///
/// let channel = Channel::new("zcanary").expect("valid channel");
/// assert_eq!(channel.as_str(), "zcanary");
/// assert!(Channel::new("bad channel").is_err());
/// ```
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Channel(String);

impl Channel {
    /// Returns the production channel.
    ///
    /// # Examples
    ///
    /// ```
    /// # use ghoul_core::types::Channel;
    /// assert_eq!(Channel::live().as_str(), "LIVE");
    /// ```
    pub fn live() -> Self {
        Self("LIVE".to_string())
    }

    /// Builds a channel and validates the name.
    ///
    /// # Errors
    ///
    /// Returns [`ChannelError`] if the name is empty, longer than 32 bytes, or
    /// contains characters other than ASCII letters, digits, `-`, `_` and `.`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use ghoul_core::types::Channel;
    /// assert!(Channel::new("LIVE").is_ok());
    /// assert!(Channel::new("").is_err());
    /// ```
    pub fn new(name: impl Into<String>) -> Result<Self, ChannelError> {
        let name = name.into();
        if name.is_empty()
            || name.len() > CHANNEL_LIMIT
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(ChannelError::Invalid { name });
        }
        Ok(Self(name))
    }

    /// Returns the channel name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for Channel {
    fn default() -> Self {
        Self::live()
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for Channel {
    type Err = ChannelError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

impl From<Channel> for String {
    fn from(channel: Channel) -> Self {
        channel.0
    }
}

impl TryFrom<String> for Channel {
    type Error = ChannelError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

/// Error returned when a channel name is invalid.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ChannelError {
    /// The name is empty, too long, or contains invalid characters.
    #[error("`{name}` is not a valid channel name")]
    Invalid {
        /// The rejected name.
        name: String,
    },
}

/// A client version upload identifier, for example `version-70bb79661b974de9`.
///
/// The value is also the directory name of an installed client version.
///
/// # Examples
///
/// ```
/// use ghoul_core::types::VersionHash;
///
/// let hash: VersionHash = "version-70bb79661b974de9".parse().expect("valid version");
/// assert_eq!(hash.as_str(), "version-70bb79661b974de9");
/// assert!("version-xxxx".parse::<VersionHash>().is_err());
/// ```
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VersionHash(String);

impl VersionHash {
    /// Builds a version hash and validates it.
    ///
    /// # Errors
    ///
    /// Returns [`VersionHashError`] unless the value starts with `version-`
    /// followed by 1 to 64 hexadecimal digits.
    ///
    /// # Examples
    ///
    /// ```
    /// # use ghoul_core::types::VersionHash;
    /// assert!(VersionHash::new("version-0123456789abcdef").is_ok());
    /// assert!(VersionHash::new("0123456789abcdef").is_err());
    /// ```
    pub fn new(value: impl Into<String>) -> Result<Self, VersionHashError> {
        let value = value.into();
        let valid = value.strip_prefix("version-").is_some_and(|hex| {
            !hex.is_empty()
                && hex.len() <= VERSION_HASH_HEX_LIMIT
                && hex.chars().all(|c| c.is_ascii_hexdigit())
        });
        if !valid {
            return Err(VersionHashError::Invalid { value });
        }
        Ok(Self(value))
    }

    /// Returns the version hash.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VersionHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for VersionHash {
    type Err = VersionHashError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

impl From<VersionHash> for String {
    fn from(hash: VersionHash) -> Self {
        hash.0
    }
}

impl TryFrom<String> for VersionHash {
    type Error = VersionHashError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

/// Error returned when a version hash is invalid.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum VersionHashError {
    /// The value is not `version-` followed by hexadecimal digits.
    #[error("`{value}` is not a valid version hash")]
    Invalid {
        /// The rejected value.
        value: String,
    },
}

/// A package file name from the package manifest.
///
/// A package name is one path component. It never contains a directory
/// separator.
///
/// # Examples
///
/// ```
/// use ghoul_core::types::PackageName;
///
/// let package = PackageName::new("RobloxApp.zip").expect("valid package");
/// assert_eq!(package.as_str(), "RobloxApp.zip");
/// assert!(PackageName::new("../RobloxApp.zip").is_err());
/// ```
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackageName(String);

impl PackageName {
    /// Builds a package name and validates it.
    ///
    /// # Errors
    ///
    /// Returns [`PackageNameError`] if the name is empty, longer than 128
    /// bytes, is `.` or `..`, or contains characters other than ASCII letters,
    /// digits, `-`, `_` and `.`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use ghoul_core::types::PackageName;
    /// assert!(PackageName::new("content-sky.zip").is_ok());
    /// assert!(PackageName::new("content/sky.zip").is_err());
    /// ```
    pub fn new(value: impl Into<String>) -> Result<Self, PackageNameError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > PACKAGE_NAME_LIMIT
            || value == "."
            || value == ".."
            || !value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(PackageNameError::Invalid { value });
        }
        Ok(Self(value))
    }

    /// Returns the package name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PackageName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for PackageName {
    type Err = PackageNameError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

impl From<PackageName> for String {
    fn from(name: PackageName) -> Self {
        name.0
    }
}

impl TryFrom<String> for PackageName {
    type Error = PackageNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

/// Error returned when a package name is invalid.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum PackageNameError {
    /// The name is empty, too long, or not a single safe path component.
    #[error("`{value}` is not a valid package name")]
    Invalid {
        /// The rejected name.
        value: String,
    },
}

/// An MD5 digest as printed in the package manifest.
///
/// # Examples
///
/// ```
/// use ghoul_core::types::Md5Hash;
///
/// let hash: Md5Hash = "FE7B3ECE E91E83F9 FADE72E8 B0F4D47F"
///     .replace(' ', "")
///     .parse()
///     .expect("valid digest");
/// assert_eq!(hash.to_hex(), "fe7b3ecee91e83f9fade72e8b0f4d47f");
/// ```
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Md5Hash([u8; 16]);

impl Md5Hash {
    /// Builds a digest from raw bytes.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Parses a digest from 32 hexadecimal characters.
    ///
    /// # Errors
    ///
    /// Returns [`Md5Error`] if the input is not exactly 32 hexadecimal
    /// characters.
    ///
    /// # Examples
    ///
    /// ```
    /// # use ghoul_core::types::Md5Hash;
    /// assert!(Md5Hash::from_hex("fe7b3ecee91e83f9fade72e8b0f4d47f").is_ok());
    /// assert!(Md5Hash::from_hex("xyz").is_err());
    /// ```
    pub fn from_hex(text: &str) -> Result<Self, Md5Error> {
        if text.len() != MD5_HEX_LENGTH {
            return Err(Md5Error::Invalid {
                value: text.to_string(),
            });
        }
        let mut bytes = [0_u8; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            let start = index * 2;
            let Some(pair) = text.get(start..start + 2) else {
                return Err(Md5Error::Invalid {
                    value: text.to_string(),
                });
            };
            *byte = u8::from_str_radix(pair, 16).map_err(|_| Md5Error::Invalid {
                value: text.to_string(),
            })?;
        }
        Ok(Self(bytes))
    }

    /// Returns the digest as lowercase hexadecimal.
    pub fn to_hex(&self) -> String {
        const HEX: [u8; 16] = *b"0123456789abcdef";
        let mut text = String::with_capacity(MD5_HEX_LENGTH);
        for byte in self.0 {
            text.push(char::from(HEX[usize::from(byte >> 4)]));
            text.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        text
    }
}

impl fmt::Display for Md5Hash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_hex())
    }
}

impl FromStr for Md5Hash {
    type Err = Md5Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_hex(text)
    }
}

impl Serialize for Md5Hash {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Md5Hash {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_hex(&text).map_err(serde::de::Error::custom)
    }
}

/// Error returned when an MD5 digest is invalid.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum Md5Error {
    /// The value is not 32 hexadecimal characters.
    #[error("`{value}` is not a valid MD5 digest")]
    Invalid {
        /// The rejected value.
        value: String,
    },
}

#[cfg(test)]
mod tests {
    use super::{Channel, Md5Hash, PackageName, VersionHash};

    #[test]
    fn channel_accepts_known_names() {
        assert_eq!(Channel::live().as_str(), "LIVE");
        assert!(Channel::new("zcanary").is_ok());
        assert!(Channel::new("z-integration_2").is_ok());
    }

    #[test]
    fn channel_rejects_bad_names() {
        assert!(Channel::new("").is_err());
        assert!(Channel::new("live channel").is_err());
        assert!(Channel::new("live/channel").is_err());
        assert!(Channel::new("a".repeat(33)).is_err());
    }

    #[test]
    fn version_hash_requires_prefix_and_hex() {
        assert!(VersionHash::new("version-0123456789abcdef").is_ok());
        assert!(VersionHash::new("version-0123456789ABCDEF").is_ok());
        assert!(VersionHash::new("version-").is_err());
        assert!(VersionHash::new("version-xyz").is_err());
        assert!(VersionHash::new("0123456789abcdef").is_err());
    }

    #[test]
    fn package_name_is_one_component() {
        assert!(PackageName::new("RobloxApp.zip").is_ok());
        assert!(PackageName::new("..").is_err());
        assert!(PackageName::new("a/b.zip").is_err());
        assert!(PackageName::new("a\\b.zip").is_err());
    }

    #[test]
    fn md5_round_trips() {
        let hash = Md5Hash::from_hex("FE7B3ECEE91E83F9FADE72E8B0F4D47F").expect("valid digest");
        assert_eq!(hash.to_hex(), "fe7b3ecee91e83f9fade72e8b0f4d47f");
        assert_eq!(Md5Hash::from_hex(&hash.to_hex()).expect("round trip"), hash);
        assert!(Md5Hash::from_hex("abc").is_err());
        assert!(Md5Hash::from_hex(&"g".repeat(32)).is_err());
    }

    #[test]
    fn serde_rejects_invalid_values() {
        assert!(serde_json::from_str::<Channel>("\"bad channel\"").is_err());
        assert!(serde_json::from_str::<VersionHash>("\"0.1\"").is_err());
        assert!(serde_json::from_str::<Md5Hash>("\"abc\"").is_err());
    }
}
