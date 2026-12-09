//! Tailing the newest client log in a directory.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use notify::{RecursiveMode, Watcher};

use crate::ActivityEvent;
use crate::event::parse_line;

const DEFAULT_POLL: Duration = Duration::from_millis(250);
const READ_CHUNK: usize = 64 * 1024;
const READ_BUDGET: usize = 4 * 1024 * 1024;
const LINE_LIMIT: usize = 64 * 1024;

/// An error from starting a log tail.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TailError {
    /// The watch thread could not start.
    #[error("could not start the log tail thread: {source}")]
    Spawn {
        /// The thread error.
        #[source]
        source: std::io::Error,
    },
}

/// Tails the newest client log in a directory.
///
/// A file system watcher wakes the tail on changes; a poll interval stays as a
/// fallback, because notifications can be missed. The tail ignores missing
/// directories and unreadable files, and never stops the caller.
///
/// # Examples
///
/// ```no_run
/// use ghoul_activity::LogTail;
///
/// let tail = LogTail::new("C:/Users/you/AppData/Local/Roblox/logs")
///     .follow(|event| {
///         let _ = event;
///     })
///     .expect("tail");
/// # drop(tail);
/// ```
#[derive(Debug, Clone)]
pub struct LogTail {
    directory: PathBuf,
    poll_interval: Duration,
}

impl LogTail {
    /// Creates a tail for a log directory.
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            poll_interval: DEFAULT_POLL,
        }
    }

    /// Creates a tail for the current user's Roblox log directory.
    ///
    /// Returns `None` when `LOCALAPPDATA` is not set.
    pub fn current_user() -> Option<Self> {
        let base = std::env::var_os("LOCALAPPDATA")?;
        Some(Self::new(PathBuf::from(base).join("Roblox").join("logs")))
    }

    /// Sets how often the tail rescans the directory.
    ///
    /// The interval bounds how long [`TailHandle::drop`] waits. The default is
    /// 250 milliseconds.
    #[must_use]
    pub fn with_poll_interval(mut self, interval: Duration) -> Self {
        self.poll_interval = interval;
        self
    }

    /// Starts watching and calls `on_event` for each parsed event.
    ///
    /// Events from the current log are replayed from the start, so an already
    /// running client reports its latest state. The callback runs on the tail
    /// thread.
    ///
    /// # Errors
    ///
    /// Returns [`TailError::Spawn`] if the thread cannot start.
    pub fn follow<F>(self, on_event: F) -> Result<TailHandle, TailError>
    where
        F: FnMut(ActivityEvent) + Send + 'static,
    {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("ghoul-log-tail".to_string())
            .spawn(move || run(&self.directory, self.poll_interval, &thread_stop, on_event))
            .map_err(|source| TailError::Spawn { source })?;
        Ok(TailHandle {
            stop,
            thread: Some(thread),
        })
    }
}

/// Stops a log tail when dropped.
pub struct TailHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl TailHandle {
    /// Stops the tail and waits for the thread.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("the log tail thread stopped unexpectedly");
        }
    }
}

impl Drop for TailHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl std::fmt::Debug for TailHandle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("TailHandle").finish_non_exhaustive()
    }
}

fn run<F>(directory: &Path, poll_interval: Duration, stop: &AtomicBool, mut on_event: F)
where
    F: FnMut(ActivityEvent),
{
    let (wake, receiver) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Err(error) = result {
            tracing::trace!(%error, "log directory watch reported an error");
        }
        wake.send(()).ok();
    })
    .ok();
    if let Some(watcher) = watcher.as_mut()
        && let Err(error) = watcher.watch(directory, RecursiveMode::NonRecursive)
    {
        tracing::debug!(%error, path = %directory.display(), "could not watch the log directory");
    }

    let mut follower = Follower::default();
    while !stop.load(Ordering::SeqCst) {
        follower.scan(directory, &mut on_event);
        match receiver.recv_timeout(poll_interval) {
            Ok(()) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(poll_interval);
            }
        }
    }
}

#[derive(Default)]
struct Follower {
    log: Option<TrackedLog>,
    in_game: bool,
}

impl Follower {
    fn scan<F>(&mut self, directory: &Path, on_event: &mut F)
    where
        F: FnMut(ActivityEvent),
    {
        let Some(path) = newest_log(directory) else {
            return;
        };
        let switch = self.log.as_ref().is_none_or(|log| log.path != path);
        if switch {
            if self.in_game {
                on_event(ActivityEvent::Left);
                self.in_game = false;
            }
            match TrackedLog::open(&path) {
                Ok(log) => self.log = Some(log),
                Err(error) => {
                    tracing::debug!(%error, path = %path.display(), "could not open the client log");
                    return;
                }
            }
        }
        if let Some(log) = self.log.as_mut() {
            log.read(on_event, &mut self.in_game);
        }
    }
}

struct TrackedLog {
    path: PathBuf,
    file: File,
    position: u64,
    pending: Vec<u8>,
    discarding: bool,
}

impl TrackedLog {
    fn open(path: &Path) -> std::io::Result<Self> {
        let file = File::open(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            file,
            position: 0,
            pending: Vec::new(),
            discarding: false,
        })
    }

    fn read<F>(&mut self, on_event: &mut F, in_game: &mut bool)
    where
        F: FnMut(ActivityEvent),
    {
        let Ok(metadata) = self.file.metadata() else {
            return;
        };
        if metadata.len() < self.position {
            self.position = 0;
            self.pending.clear();
            self.discarding = false;
        }
        if metadata.len() == self.position {
            return;
        }
        if self.file.seek(SeekFrom::Start(self.position)).is_err() {
            return;
        }

        let mut buffer = vec![0_u8; READ_CHUNK];
        let mut budget = READ_BUDGET;
        while budget > 0 {
            match self.file.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    self.position += read as u64;
                    budget = budget.saturating_sub(read);
                    self.feed(&buffer[..read], on_event, in_game);
                }
                Err(error) => {
                    tracing::debug!(%error, path = %self.path.display(), "could not read the client log");
                    break;
                }
            }
        }
    }

    fn feed<F>(&mut self, bytes: &[u8], on_event: &mut F, in_game: &mut bool)
    where
        F: FnMut(ActivityEvent),
    {
        let mut start = 0;
        for (index, &byte) in bytes.iter().enumerate() {
            if byte != b'\n' {
                continue;
            }
            if !self.discarding {
                self.pending.extend_from_slice(&bytes[start..index]);
                self.handle_line(on_event, in_game);
            }
            self.pending.clear();
            self.discarding = false;
            start = index + 1;
        }
        if start < bytes.len() && !self.discarding {
            self.pending.extend_from_slice(&bytes[start..]);
            if self.pending.len() > LINE_LIMIT {
                self.pending.clear();
                self.discarding = true;
            }
        }
    }

    fn handle_line<F>(&self, on_event: &mut F, in_game: &mut bool)
    where
        F: FnMut(ActivityEvent),
    {
        let line = String::from_utf8_lossy(&self.pending);
        let Some(event) = parse_line(line.trim_end_matches('\r')) else {
            return;
        };
        *in_game = matches!(event, ActivityEvent::Joined { .. });
        on_event(event);
    }
}

fn newest_log(directory: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(directory).ok()?;
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.ends_with(".log") || !name.contains("_Player_") || name.contains("_CrashHandler_")
        {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let time = metadata
            .created()
            .or_else(|_| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        if newest
            .as_ref()
            .is_none_or(|(newest_time, _)| time > *newest_time)
        {
            newest = Some((time, entry.path()));
        }
    }
    newest.map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write as _;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::LogTail;
    use crate::ActivityEvent;

    const JOIN: &str = "2026-12-09T16:44:50.843Z,1.8,1b54,6 [FLog::Output] ! Joining game \
                        '0b8aec2c-1c1c-4db4-9ad8-1a0d1e0a1e0a' place 1818 at 192.0.2.1\n";
    const LEAVE: &str = "2026-12-09T16:44:56.745Z,7.7,0a28,7 [FLog::Network] \
                         Time to disconnect replication data: 0.3\n";

    #[test]
    fn follows_appends() {
        let directory = tempfile::tempdir().expect("temp dir");
        let log = directory
            .path()
            .join("0.1.0_20261209T164449Z_Player_TEST_last.log");
        fs::write(&log, JOIN).expect("write log");

        let (sender, receiver) = mpsc::channel();
        let tail = LogTail::new(directory.path())
            .with_poll_interval(Duration::from_millis(20))
            .follow(move |event| {
                sender.send(event).ok();
            })
            .expect("tail");

        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)),
            Ok(ActivityEvent::Joined { .. })
        ));

        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(&log)
            .expect("open log");
        file.write_all(LEAVE.as_bytes()).expect("append");
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(2)).ok(),
            Some(ActivityEvent::Left)
        );
        drop(tail);
    }

    #[test]
    fn switches_to_a_new_log() {
        let directory = tempfile::tempdir().expect("temp dir");
        let first = directory
            .path()
            .join("0.1.0_20261209T164449Z_Player_AAAAA_last.log");
        fs::write(&first, JOIN).expect("write log");

        let (sender, receiver) = mpsc::channel();
        let tail = LogTail::new(directory.path())
            .with_poll_interval(Duration::from_millis(20))
            .follow(move |event| {
                sender.send(event).ok();
            })
            .expect("tail");

        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)),
            Ok(ActivityEvent::Joined { .. })
        ));

        std::thread::sleep(Duration::from_millis(30));
        let second = directory
            .path()
            .join("0.1.0_20261209T170000Z_Player_BBBBB_last.log");
        fs::write(&second, JOIN).expect("write log");

        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(2)).ok(),
            Some(ActivityEvent::Left)
        );
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)),
            Ok(ActivityEvent::Joined { .. })
        ));
        drop(tail);
    }

    #[test]
    fn ignores_files_that_are_not_player_logs() {
        let directory = tempfile::tempdir().expect("temp dir");
        fs::write(
            directory
                .path()
                .join("0.1.0_20261209T164449Z_Player_TEST_extra.log"),
            JOIN,
        )
        .expect("write");
        fs::write(directory.path().join("notes.txt"), JOIN).expect("write");

        let (sender, receiver) = mpsc::channel();
        let tail = LogTail::new(directory.path())
            .with_poll_interval(Duration::from_millis(20))
            .follow(move |event| {
                sender.send(event).ok();
            })
            .expect("tail");

        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)),
            Ok(ActivityEvent::Joined { .. })
        ));
        assert!(receiver.recv_timeout(Duration::from_millis(100)).is_err());
        drop(tail);
    }

    #[test]
    fn a_bad_utf8_line_is_ignored() {
        let directory = tempfile::tempdir().expect("temp dir");
        let log = directory
            .path()
            .join("0.1.0_20261209T164449Z_Player_TEST_last.log");
        let mut content = vec![0xFF_u8, 0xFE];
        content.extend_from_slice(b"\n");
        content.extend_from_slice(JOIN.as_bytes());
        fs::write(&log, content).expect("write log");

        let (sender, receiver) = mpsc::channel();
        let tail = LogTail::new(directory.path())
            .with_poll_interval(Duration::from_millis(20))
            .follow(move |event| {
                sender.send(event).ok();
            })
            .expect("tail");

        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)),
            Ok(ActivityEvent::Joined { .. })
        ));
        drop(tail);
    }
}
