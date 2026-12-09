//! Activity events from client log lines.

use std::fmt;

/// A Roblox place identifier.
///
/// # Examples
///
/// ```
/// use ghoul_activity::PlaceId;
///
/// let place = PlaceId::new(1818);
/// assert_eq!(place.get(), 1818);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaceId(u64);

impl PlaceId {
    /// Creates a place identifier.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Returns the numeric identifier.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PlaceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl From<u64> for PlaceId {
    fn from(id: u64) -> Self {
        Self::new(id)
    }
}

/// A server job identifier.
///
/// # Examples
///
/// ```
/// use ghoul_activity::JobId;
///
/// let job = JobId::new("0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a");
/// assert!(job.is_some());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JobId(String);

impl JobId {
    /// Creates a job identifier from a UUID string.
    ///
    /// The value must be 32 hexadecimal digits or 36 characters in UUID form.
    pub fn new(value: &str) -> Option<Self> {
        let bytes = value.as_bytes();
        let digits = match bytes.len() {
            32 => bytes,
            36 => {
                let hyphens = [8, 13, 18, 23];
                if hyphens.iter().any(|&index| bytes.get(index) != Some(&b'-')) {
                    return None;
                }
                let mut digits = Vec::with_capacity(32);
                for (index, &byte) in bytes.iter().enumerate() {
                    if !hyphens.contains(&index) {
                        digits.push(byte);
                    }
                }
                return Self::from_digits(&digits).map(|()| Self(value.to_string()));
            }
            _ => return None,
        };
        Self::from_digits(digits)?;
        Some(Self(value.to_string()))
    }

    fn from_digits(digits: &[u8]) -> Option<()> {
        if digits.iter().all(u8::is_ascii_hexdigit) {
            Some(())
        } else {
            None
        }
    }

    /// Returns the identifier as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// A change in the client's game activity.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ActivityEvent {
    /// The client started joining a place.
    ///
    /// A join can still fail; a later [`ActivityEvent::Left`] or client exit
    /// ends the activity.
    Joined {
        /// The place being joined.
        place_id: PlaceId,
        /// The server job being joined.
        job_id: JobId,
    },
    /// The client disconnected from the current place.
    Left,
}

const JOIN_MARKER: &str = "[FLog::Output] ! Joining game '";
const DISCONNECT_MARKER: &str = "[FLog::Network] Time to disconnect replication data:";
const LEAVE_MARKER: &str = "[FLog::SingleSurfaceApp] leaveUGCGameInternal";

/// Parses one complete client log line.
///
/// Unknown lines and malformed entries return `None`. The input is never
/// expected to be trusted and never panics.
///
/// # Examples
///
/// ```
/// use ghoul_activity::{ActivityEvent, parse_line};
///
/// let line = "2026-12-09T16:44:50.843Z,1.8,1b54,6 [FLog::Output] ! Joining game \
///             '0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a' place 1818 at 192.0.2.1";
/// assert!(matches!(parse_line(line), Some(ActivityEvent::Joined { .. })));
/// ```
pub fn parse_line(line: &str) -> Option<ActivityEvent> {
    if let Some(event) = parse_join(line) {
        return Some(event);
    }
    if line.contains(DISCONNECT_MARKER) || line.contains(LEAVE_MARKER) {
        return Some(ActivityEvent::Left);
    }
    None
}

fn parse_join(line: &str) -> Option<ActivityEvent> {
    let start = line.find(JOIN_MARKER)? + JOIN_MARKER.len();
    let rest = line.get(start..)?;
    let job_end = rest.find('\'')?;
    let job_id = JobId::new(rest.get(..job_end)?)?;
    let rest = rest.get(job_end + 1..)?.strip_prefix(" place ")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let place_id = rest.get(..digits)?.parse::<u64>().ok()?;
    rest.get(digits..)?.strip_prefix(" at ")?;
    Some(ActivityEvent::Joined {
        place_id: PlaceId::new(place_id),
        job_id,
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{ActivityEvent, JobId, PlaceId, parse_line};

    const JOIN: &str = "2026-12-09T16:44:50.843Z,1.843705,1b54,6 [FLog::Output] ! Joining game \
                        '0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a' place 1818 at 192.0.2.1";

    #[test]
    fn parses_a_join() {
        let event = parse_line(JOIN).expect("join");
        let ActivityEvent::Joined { place_id, job_id } = event else {
            panic!("expected a join");
        };
        assert_eq!(place_id, PlaceId::new(1818));
        assert_eq!(job_id.as_str(), "0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a");
    }

    #[test]
    fn parses_a_disconnect() {
        let line = "2026-12-09T16:44:56.745Z,7.745026,0a28,7 [FLog::Network] \
                    Time to disconnect replication data: 0.324600";
        assert_eq!(parse_line(line), Some(ActivityEvent::Left));
    }

    #[test]
    fn parses_a_window_close() {
        let line = "2026-12-09T19:12:08.183Z,8839.183594,1380,6,Info [FLog::SingleSurfaceApp] \
                    leaveUGCGameInternal";
        assert_eq!(parse_line(line), Some(ActivityEvent::Left));
    }

    #[test]
    fn ignores_unknown_lines() {
        for line in [
            "",
            "hello",
            "[FLog::Output] ! Joining game",
            "[FLog::Output] ! Joining game 'not-a-job' place 1 at 192.0.2.1",
            "[FLog::Output] ! Joining game '0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a' place x at 192.0.2.1",
            "[FLog::Output] ! Joining game '0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a' place 1",
            "[FLog::Network] Time to disconnect replication data",
        ] {
            assert_eq!(parse_line(line), None, "{line}");
        }
    }

    #[test]
    fn ignores_a_place_that_overflows() {
        let line = "[FLog::Output] ! Joining game '0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a' \
                    place 18446744073709551616 at 192.0.2.1";
        assert_eq!(parse_line(line), None);
    }

    #[test]
    fn rejects_bad_job_ids() {
        assert!(JobId::new("").is_none());
        assert!(JobId::new("0b8aec2c1c1c4db49ad81a0d1e0a1e0a").is_some());
        assert!(JobId::new("0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a").is_some());
        assert!(JobId::new("0b8aec2c1c1c4db49ad81a0d1e0a1e0").is_none());
        assert!(JobId::new("0b8aec2c_1c1c_4db4_9ad8_1a0d1e0a1e0a").is_none());
        assert!(JobId::new("z0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a").is_none());
    }

    proptest! {
        #[test]
        fn arbitrary_lines_never_panic(line in any::<String>()) {
            let _ = parse_line(&line);
        }

        #[test]
        fn a_join_prefix_never_panics(
            job in any::<String>(),
            place in any::<String>(),
        ) {
            let line = format!(
                "x [FLog::Output] ! Joining game '{job}' place {place} at 192.0.2.1"
            );
            if let Some(ActivityEvent::Joined { job_id, .. }) = parse_line(&line) {
                prop_assert_eq!(job_id.as_str(), job);
            }
        }
    }
}
