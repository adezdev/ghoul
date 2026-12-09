//! The presence worker and its Discord adapter.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, Timestamps};
use discord_rich_presence::{DiscordIpc as _, DiscordIpcClient};

use crate::{PresenceConfig, PresenceError};

/// What the presence shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PresenceActivity {
    /// The player is in a game.
    InGame,
    /// No game is running; the presence is cleared.
    Idle,
}

#[derive(Debug)]
pub(crate) enum Command {
    Activity(PresenceActivity),
    Stop,
}

trait Ipc {
    fn connect(&mut self) -> Result<(), PresenceError>;
    fn set(&mut self, activity: Activity<'_>) -> Result<(), PresenceError>;
    fn clear(&mut self) -> Result<(), PresenceError>;
    fn disconnect(&mut self);
}

struct Discord {
    application_id: String,
    client: Option<DiscordIpcClient>,
}

impl Discord {
    fn new(application_id: &str) -> Self {
        Self {
            application_id: application_id.to_string(),
            client: None,
        }
    }
}

impl Ipc for Discord {
    fn connect(&mut self) -> Result<(), PresenceError> {
        let mut client = DiscordIpcClient::new(&self.application_id);
        client.connect()?;
        self.client = Some(client);
        Ok(())
    }

    fn set(&mut self, activity: Activity<'_>) -> Result<(), PresenceError> {
        match self.client.as_mut() {
            Some(client) => {
                client.set_activity(activity)?;
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn clear(&mut self) -> Result<(), PresenceError> {
        match self.client.as_mut() {
            Some(client) => {
                client.clear_activity()?;
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn disconnect(&mut self) {
        if let Some(mut client) = self.client.take()
            && let Err(error) = client.close()
        {
            tracing::debug!(%error, "could not close the Discord connection");
        }
    }
}

pub(crate) fn run(config: &PresenceConfig, receiver: &Receiver<Command>) {
    run_loop(
        Discord::new(config.application_id()),
        receiver,
        config.reconnect_interval(),
    );
}

fn run_loop(mut ipc: impl Ipc, receiver: &Receiver<Command>, reconnect: Duration) {
    let mut activity = None;
    let mut joined_at = 0;
    let mut connected = false;

    loop {
        let command = match receiver.recv_timeout(reconnect) {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };

        if let Some(command) = command {
            match command {
                Command::Stop => break,
                Command::Activity(next) => {
                    if matches!(next, PresenceActivity::InGame) && activity != Some(next) {
                        joined_at = unix_now();
                    }
                    activity = Some(next);
                }
            }
        }

        if !connected && activity.is_some() {
            match ipc.connect() {
                Ok(()) => connected = true,
                Err(error) => {
                    tracing::debug!(%error, "could not connect to Discord");
                    continue;
                }
            }
        }

        if connected {
            let result = match activity {
                Some(PresenceActivity::InGame) => ipc.set(in_game_activity(joined_at)),
                Some(PresenceActivity::Idle) => ipc.clear(),
                None => Ok(()),
            };
            if let Err(error) = result {
                tracing::debug!(%error, "could not update the Discord presence");
                connected = false;
                ipc.disconnect();
            }
        }
    }

    if connected && let Err(error) = ipc.clear() {
        tracing::debug!(%error, "could not clear the Discord presence");
    }
    ipc.disconnect();
}

fn in_game_activity(joined_at: i64) -> Activity<'static> {
    Activity::new()
        .details("Playing Roblox")
        .state("In a game")
        .timestamps(Timestamps::new().start(joined_at))
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use discord_rich_presence::activity::Activity;

    use super::{Command, Ipc, PresenceActivity, run_loop};
    use crate::PresenceError;

    #[derive(Default)]
    struct State {
        connects: usize,
        sets: usize,
        clears: usize,
    }

    struct FakeIpc {
        state: Arc<Mutex<State>>,
        failures: Arc<AtomicUsize>,
    }

    impl FakeIpc {
        fn new(failures: usize) -> (Self, Arc<Mutex<State>>) {
            let state = Arc::new(Mutex::new(State::default()));
            (
                Self {
                    state: Arc::clone(&state),
                    failures: Arc::new(AtomicUsize::new(failures)),
                },
                state,
            )
        }
    }

    impl Ipc for FakeIpc {
        fn connect(&mut self) -> Result<(), PresenceError> {
            if self.failures.load(Ordering::SeqCst) > 0 {
                self.failures.fetch_sub(1, Ordering::SeqCst);
                return Err(PresenceError::InvalidApplicationId {
                    value: "fake".to_string(),
                });
            }
            if let Ok(mut state) = self.state.lock() {
                state.connects += 1;
            }
            Ok(())
        }

        fn set(&mut self, _activity: Activity<'_>) -> Result<(), PresenceError> {
            if let Ok(mut state) = self.state.lock() {
                state.sets += 1;
            }
            Ok(())
        }

        fn clear(&mut self) -> Result<(), PresenceError> {
            if let Ok(mut state) = self.state.lock() {
                state.clears += 1;
            }
            Ok(())
        }

        fn disconnect(&mut self) {}
    }

    fn wait_for(state: &Arc<Mutex<State>>, check: impl Fn(&State) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Ok(state) = state.lock()
                && check(&state)
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let observed = state
            .lock()
            .map(|state| (state.connects, state.sets, state.clears));
        panic!("timed out waiting for the presence worker: {observed:?}");
    }

    #[test]
    fn connects_and_sets_an_activity() {
        let (ipc, state) = FakeIpc::new(0);
        let (sender, receiver) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            run_loop(ipc, &receiver, Duration::from_millis(20));
        });
        sender
            .send(Command::Activity(PresenceActivity::InGame))
            .ok();
        wait_for(&state, |state| state.sets == 1);
        let observed = state.lock().expect("state");
        assert_eq!(observed.connects, 1);
        drop(observed);
        sender.send(Command::Stop).ok();
        thread.join().expect("worker");
    }

    #[test]
    fn retries_a_failed_connection() {
        let (ipc, state) = FakeIpc::new(2);
        let (sender, receiver) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            run_loop(ipc, &receiver, Duration::from_millis(20));
        });
        sender
            .send(Command::Activity(PresenceActivity::InGame))
            .ok();
        wait_for(&state, |state| state.sets == 1);
        assert_eq!(state.lock().expect("state").connects, 1);
        sender.send(Command::Stop).ok();
        thread.join().expect("worker");
    }

    #[test]
    fn clears_on_idle() {
        let (ipc, state) = FakeIpc::new(0);
        let (sender, receiver) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            run_loop(ipc, &receiver, Duration::from_millis(20));
        });
        sender
            .send(Command::Activity(PresenceActivity::InGame))
            .ok();
        wait_for(&state, |state| state.sets == 1);
        sender.send(Command::Activity(PresenceActivity::Idle)).ok();
        wait_for(&state, |state| state.clears >= 1);
        sender.send(Command::Stop).ok();
        thread.join().expect("worker");
    }

    #[test]
    fn clears_before_stopping() {
        let (ipc, state) = FakeIpc::new(0);
        let (sender, receiver) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            run_loop(ipc, &receiver, Duration::from_millis(20));
        });
        sender
            .send(Command::Activity(PresenceActivity::InGame))
            .ok();
        wait_for(&state, |state| state.sets == 1);
        sender.send(Command::Stop).ok();
        thread.join().expect("worker");
        assert_eq!(state.lock().expect("state").clears, 1);
    }
}
