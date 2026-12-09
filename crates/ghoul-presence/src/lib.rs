//! Discord rich presence for Ghoul.
//!
//! Presence is opt-in and never blocks or fails a launch. The discord
//! application identifier is read from `GHOUL_DISCORD_APP_ID` at build time,
//! with a runtime override for development.
#![forbid(unsafe_code)]

mod worker;

use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

pub use worker::PresenceActivity;

/// The environment variable that holds the Discord application identifier.
pub const APPLICATION_ID_ENV: &str = "GHOUL_DISCORD_APP_ID";

/// Returns the configured Discord application identifier.
///
/// The runtime environment takes precedence so a development build can run
/// without a rebuild. Without an identifier, presence cannot start.
pub fn configured_application_id() -> Option<String> {
    std::env::var(APPLICATION_ID_ENV)
        .ok()
        .filter(|id| !id.is_empty())
        .or_else(|| option_env!("GHOUL_DISCORD_APP_ID").map(str::to_owned))
}

/// Settings for one presence session.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use ghoul_presence::PresenceConfig;
///
/// let config = PresenceConfig::new("123456789012345678")
///     .with_reconnect_interval(Duration::from_secs(5));
/// assert_eq!(config.reconnect_interval(), Duration::from_secs(5));
/// ```
#[derive(Debug, Clone)]
pub struct PresenceConfig {
    application_id: String,
    reconnect_interval: Duration,
}

impl PresenceConfig {
    /// Creates settings for a Discord application.
    pub fn new(application_id: impl Into<String>) -> Self {
        Self {
            application_id: application_id.into(),
            reconnect_interval: Duration::from_secs(15),
        }
    }

    /// Sets how often the worker retries a failed connection.
    #[must_use]
    pub fn with_reconnect_interval(mut self, interval: Duration) -> Self {
        self.reconnect_interval = interval;
        self
    }

    /// Returns the Discord application identifier.
    pub fn application_id(&self) -> &str {
        &self.application_id
    }

    /// Returns the reconnect interval.
    pub fn reconnect_interval(&self) -> Duration {
        self.reconnect_interval
    }
}

/// An error from a presence session.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PresenceError {
    /// The application identifier is not a Discord snowflake.
    #[error("`{value}` is not a Discord application identifier")]
    InvalidApplicationId {
        /// The rejected value.
        value: String,
    },
    /// The presence thread could not start.
    #[error("could not start the presence thread: {source}")]
    Spawn {
        /// The thread error.
        #[source]
        source: std::io::Error,
    },
    /// The Discord IPC returned an error.
    #[error("Discord IPC failed: {0}")]
    Discord(#[from] discord_rich_presence::error::Error),
}

/// A running presence session.
///
/// The session owns a background thread. [`Presence::update`] only queues a
/// change, so it never waits on Discord.
///
/// # Examples
///
/// ```no_run
/// use ghoul_presence::{Presence, PresenceActivity, PresenceConfig};
///
/// let presence = Presence::start(PresenceConfig::new("123456789012345678"))
///     .expect("presence");
/// presence.update(PresenceActivity::InGame);
/// presence.update(PresenceActivity::Idle);
/// # presence.stop();
/// ```
#[derive(Debug)]
pub struct Presence {
    commands: mpsc::Sender<worker::Command>,
    thread: Option<JoinHandle<()>>,
}

impl Presence {
    /// Starts a presence session.
    ///
    /// The worker connects to the local Discord IPC in the background and
    /// retries after a failure. A missing Discord client is not an error.
    ///
    /// # Errors
    ///
    /// Returns [`PresenceError::InvalidApplicationId`] when the identifier is
    /// not a snowflake, and [`PresenceError::Spawn`] when the thread cannot
    /// start.
    pub fn start(config: PresenceConfig) -> Result<Self, PresenceError> {
        if !valid_application_id(&config.application_id) {
            return Err(PresenceError::InvalidApplicationId {
                value: config.application_id,
            });
        }
        let (commands, receiver) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("ghoul-presence".to_string())
            .spawn(move || worker::run(&config, &receiver))
            .map_err(|source| PresenceError::Spawn { source })?;
        Ok(Self {
            commands,
            thread: Some(thread),
        })
    }

    /// Queues an activity change.
    ///
    /// Returns immediately. A stopped worker drops the change.
    pub fn update(&self, activity: PresenceActivity) {
        if self
            .commands
            .send(worker::Command::Activity(activity))
            .is_err()
        {
            tracing::debug!("presence worker is not running");
        }
    }

    /// Stops the worker and closes the Discord connection.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if self.commands.send(worker::Command::Stop).is_err() {
            tracing::trace!("presence worker already stopped");
        }
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("the presence thread stopped unexpectedly");
        }
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        if self.commands.send(worker::Command::Stop).is_err() {
            tracing::trace!("presence worker already stopped");
        }
    }
}

fn valid_application_id(value: &str) -> bool {
    (15..=21).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::{Presence, PresenceConfig, PresenceError, valid_application_id};

    #[test]
    fn validates_application_ids() {
        assert!(valid_application_id("123456789012345678"));
        assert!(!valid_application_id(""));
        assert!(!valid_application_id("123"));
        assert!(!valid_application_id("12345678901234567x"));
        assert!(!valid_application_id("-12345678901234568"));
    }

    #[test]
    fn rejects_a_bad_application_id() {
        let result = Presence::start(PresenceConfig::new("not an id"));
        assert!(matches!(
            result,
            Err(PresenceError::InvalidApplicationId { .. })
        ));
    }
}
