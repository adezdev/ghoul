//! Parser for `roblox-player:` launch URIs.

use std::ffi::OsString;
use std::fmt;

const SCHEME: &str = "roblox-player:";
const MAX_FIELDS: usize = 64;

/// The link that opens the client's home experience when there is no game.
///
/// Verified on 2026-12-10 with client 0.750.0.7502041: the client opens its
/// home experience and stays running. The form matches what the Roblox web
/// site sends to the protocol handler. See `docs/architecture.md`.
pub const APP_LAUNCH_URI: &str = "roblox-player:1+launchmode:app";

/// Returns the arguments that start the client.
///
/// A game link is passed unchanged, because the client parses the URI itself.
/// Without a link the client receives [`APP_LAUNCH_URI`], which opens its home
/// experience. A launch with no argument at all can exit instead of showing
/// the home experience, so Ghoul always passes one.
///
/// The returned arguments may contain a launch ticket. Never log them.
///
/// # Examples
///
/// ```
/// use std::ffi::OsString;
///
/// use ghoul_core::launch::{APP_LAUNCH_URI, LaunchUri, client_arguments};
///
/// assert_eq!(client_arguments(None), vec![OsString::from(APP_LAUNCH_URI)]);
/// let link = LaunchUri::parse("roblox-player:1+launchmode:play").expect("valid URI");
/// assert_eq!(client_arguments(Some(&link)).len(), 1);
/// ```
#[must_use]
pub fn client_arguments(uri: Option<&LaunchUri>) -> Vec<OsString> {
    match uri {
        Some(uri) => vec![OsString::from(uri.to_uri())],
        None => vec![OsString::from(APP_LAUNCH_URI)],
    }
}

/// A parsed `roblox-player:` launch URI.
///
/// The field order and unknown fields are preserved so the URI can be passed
/// to the client unchanged.
///
/// The `gameinfo` field carries a launch ticket. It is kept for the client but
/// never shown in [`Debug`] output.
///
/// # Examples
///
/// ```
/// use ghoul_core::launch::LaunchUri;
///
/// let uri = LaunchUri::parse("roblox-player:1+launchmode:play+launchtime:1700").expect("valid URI");
/// assert_eq!(uri.protocol(), 1);
/// assert_eq!(uri.launch_mode(), Some("play"));
/// assert_eq!(uri.to_string(), "roblox-player:1+launchmode:play+launchtime:1700");
/// ```
#[derive(Clone, Eq, PartialEq)]
pub struct LaunchUri {
    protocol: u32,
    fields: Vec<(String, String)>,
}

impl LaunchUri {
    /// Parses a launch URI.
    ///
    /// # Errors
    ///
    /// Returns [`LaunchUriError`] if the scheme is missing, the protocol
    /// version is not a number, or a field has no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use ghoul_core::launch::LaunchUri;
    ///
    /// assert!(LaunchUri::parse("https://example.com").is_err());
    /// assert!(LaunchUri::parse("roblox-player:1+launchmode:play").is_ok());
    /// ```
    pub fn parse(input: &str) -> Result<Self, LaunchUriError> {
        let matched_scheme = input
            .get(..SCHEME.len())
            .filter(|prefix| prefix.eq_ignore_ascii_case(SCHEME));
        let Some(rest) = matched_scheme.and_then(|_| input.get(SCHEME.len()..)) else {
            return Err(LaunchUriError::WrongScheme);
        };

        let mut parts = rest.split('+');
        let Some(protocol) = parts.next().filter(|part| !part.is_empty()) else {
            return Err(LaunchUriError::MissingProtocol);
        };
        let protocol = protocol
            .parse::<u32>()
            .map_err(|_| LaunchUriError::BadProtocol {
                value: protocol.to_string(),
            })?;

        let mut fields = Vec::new();
        for (index, part) in parts.enumerate() {
            if fields.len() >= MAX_FIELDS {
                return Err(LaunchUriError::TooManyFields);
            }
            let position = index + 1;
            let Some((key, value)) = part.split_once(':') else {
                return Err(LaunchUriError::MalformedField { position });
            };
            if key.is_empty() {
                return Err(LaunchUriError::EmptyKey { position });
            }
            fields.push((key.to_string(), value.to_string()));
        }

        Ok(Self { protocol, fields })
    }

    /// Returns the protocol version, normally `1`.
    pub fn protocol(&self) -> u32 {
        self.protocol
    }

    /// Returns the first value for a field.
    ///
    /// Field names are matched exactly as received.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// Returns all fields in URI order.
    pub fn fields(&self) -> impl Iterator<Item = (&str, &str)> {
        self.fields
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    /// Returns the launch mode, for example `play`.
    pub fn launch_mode(&self) -> Option<&str> {
        self.field("launchmode")
    }

    /// Returns the launch ticket value.
    ///
    /// The value is a credential for the launch and must not be logged.
    pub fn game_info(&self) -> Option<&str> {
        self.field("gameinfo")
    }

    /// Returns the launch time.
    pub fn launch_time(&self) -> Option<&str> {
        self.field("launchtime")
    }

    /// Returns the place launcher URL.
    pub fn place_launcher_url(&self) -> Option<&str> {
        self.field("placelauncherurl")
    }

    /// Returns the requested Roblox locale.
    pub fn roblox_locale(&self) -> Option<&str> {
        self.field("robloxLocale")
    }

    /// Returns the requested game locale.
    pub fn game_locale(&self) -> Option<&str> {
        self.field("gameLocale")
    }

    /// Rebuilds the URI.
    pub fn to_uri(&self) -> String {
        let mut uri = format!("{SCHEME}{}", self.protocol);
        for (key, value) in &self.fields {
            uri.push('+');
            uri.push_str(key);
            uri.push(':');
            uri.push_str(value);
        }
        uri
    }
}

impl fmt::Display for LaunchUri {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_uri())
    }
}

impl fmt::Debug for LaunchUri {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Fields<'a>(&'a [(String, String)]);

        impl fmt::Debug for Fields<'_> {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut list = formatter.debug_list();
                for (key, value) in self.0 {
                    if is_sensitive(key) {
                        list.entry(&(key.as_str(), "<redacted>"));
                    } else {
                        list.entry(&(key.as_str(), value.as_str()));
                    }
                }
                list.finish()
            }
        }

        formatter
            .debug_struct("LaunchUri")
            .field("protocol", &self.protocol)
            .field("fields", &Fields(&self.fields))
            .finish()
    }
}

impl std::str::FromStr for LaunchUri {
    type Err = LaunchUriError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

fn is_sensitive(key: &str) -> bool {
    key.eq_ignore_ascii_case("gameinfo")
        || key.eq_ignore_ascii_case("accesscode")
        || key.eq_ignore_ascii_case("ticket")
}

/// Error returned when a launch URI is invalid.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum LaunchUriError {
    /// The URI does not use the `roblox-player:` scheme.
    #[error("URI does not start with `roblox-player:`")]
    WrongScheme,
    /// The URI has no protocol version.
    #[error("launch URI has no protocol version")]
    MissingProtocol,
    /// The protocol version is not a number.
    #[error("protocol version `{value}` is not a number")]
    BadProtocol {
        /// The rejected value.
        value: String,
    },
    /// A field has no separator.
    #[error("field {position} has no `:` separator")]
    MalformedField {
        /// One-based field number after the protocol version.
        position: usize,
    },
    /// A field has no key.
    #[error("field {position} has an empty key")]
    EmptyKey {
        /// One-based field number after the protocol version.
        position: usize,
    },
    /// The URI has more fields than this crate accepts.
    #[error("launch URI has too many fields")]
    TooManyFields,
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use proptest::prelude::*;

    use super::{APP_LAUNCH_URI, LaunchUri, LaunchUriError, client_arguments};

    const SAMPLE: &str = "roblox-player:1+launchmode:play+gameinfo:secretvalue+launchtime:1700000000000+placelauncherurl:https%3A%2F%2Fassetgame.roblox.com%2Fgame%2Fplacelauncher.ashx+robloxLocale:en_us+gameLocale:en_us";

    #[test]
    fn parses_the_known_fields() {
        let uri = LaunchUri::parse(SAMPLE).expect("sample parses");
        assert_eq!(uri.protocol(), 1);
        assert_eq!(uri.launch_mode(), Some("play"));
        assert_eq!(uri.game_info(), Some("secretvalue"));
        assert_eq!(uri.launch_time(), Some("1700000000000"));
        assert_eq!(uri.roblox_locale(), Some("en_us"));
        assert_eq!(uri.game_locale(), Some("en_us"));
        assert!(uri.place_launcher_url().is_some());
    }

    #[test]
    fn preserves_unknown_fields_and_order() {
        let uri = LaunchUri::parse("roblox-player:1+custom:value+launchmode:play+another:a:b")
            .expect("URI parses");
        let fields: Vec<(&str, &str)> = uri.fields().collect();
        assert_eq!(
            fields,
            vec![
                ("custom", "value"),
                ("launchmode", "play"),
                ("another", "a:b"),
            ]
        );
        assert_eq!(
            uri.to_string(),
            "roblox-player:1+custom:value+launchmode:play+another:a:b"
        );
    }

    #[test]
    fn debug_redacts_the_ticket() {
        let uri = LaunchUri::parse(SAMPLE).expect("sample parses");
        let debug = format!("{uri:?}");
        assert!(!debug.contains("secretvalue"));
        assert!(debug.contains("<redacted>"));
    }

    #[test]
    fn rejects_malformed_values() {
        assert!(matches!(
            LaunchUri::parse("https://example.com"),
            Err(LaunchUriError::WrongScheme)
        ));
        assert!(matches!(
            LaunchUri::parse("roblox-player:"),
            Err(LaunchUriError::MissingProtocol)
        ));
        assert!(matches!(
            LaunchUri::parse("roblox-player:1+novalue"),
            Err(LaunchUriError::MalformedField { .. })
        ));
        assert!(matches!(
            LaunchUri::parse("roblox-player:1+:value"),
            Err(LaunchUriError::EmptyKey { .. })
        ));
    }

    #[test]
    fn accepts_case_insensitive_scheme() {
        assert!(LaunchUri::parse("ROBLOX-PLAYER:1+launchmode:play").is_ok());
    }

    /// A recorded game link. The ticket value and the place are made up.
    const RECORDED_PLAY_LINK: &str = "roblox-player:1+launchmode:play+gameinfo:GHOULTESTTICKET0000+launchtime:1765339200123+placelauncherurl:https%3A%2F%2Fassetgame.roblox.com%2Fgame%2Fplacelauncher.ashx%3FplaceId%3D920587237+robloxLocale:en_us+gameLocale:en_us+channel:LIVE";

    /// A recorded link that opens the client with no game. It carries no
    /// ticket and keeps the case of the launch mode.
    const RECORDED_APP_LINK: &str =
        "roblox-player:1+launchmode:App+robloxLocale:en_us+gameLocale:en_us";

    #[test]
    fn recorded_links_reach_the_client_unchanged() {
        for recorded in [RECORDED_PLAY_LINK, RECORDED_APP_LINK] {
            let link = LaunchUri::parse(recorded).expect("the recorded link parses");
            let arguments = client_arguments(Some(&link));
            assert_eq!(arguments, vec![OsString::from(recorded)]);
        }
    }

    #[test]
    fn a_launch_without_a_game_opens_the_home_experience() {
        assert_eq!(client_arguments(None), vec![OsString::from(APP_LAUNCH_URI)]);
        let parsed = LaunchUri::parse(APP_LAUNCH_URI).expect("the app link parses");
        assert_eq!(parsed.launch_mode(), Some("app"));
        assert!(parsed.game_info().is_none());
    }

    proptest! {
        #[test]
        fn any_text_does_not_panic(text in "\\PC{0,500}") {
            let _ = LaunchUri::parse(&text);
        }

        #[test]
        fn generated_uris_round_trip(
            protocol in 1_u32..10,
            fields in proptest::collection::vec(
                ("[a-zA-Z][a-zA-Z0-9]{0,10}", "[A-Za-z0-9_./:%-]{0,40}"),
                0..8,
            ),
        ) {
            let mut text = format!("roblox-player:{protocol}");
            for (key, value) in &fields {
                text.push('+');
                text.push_str(key);
                text.push(':');
                text.push_str(value);
            }
            let parsed = LaunchUri::parse(&text).expect("generated URI parses");
            prop_assert_eq!(parsed.to_uri(), text);
            prop_assert_eq!(parsed.fields().count(), fields.len());
        }
    }
}
