//! Discord presence and client activity wiring.
//!
//! Presence is off by default. When enabled, a worker thread owns the Discord
//! connection and a log tail feeds it join and leave events. Nothing here
//! blocks a launch.

use ghoul_activity::{ActivityEvent, LogTail};
use ghoul_presence::{Presence, PresenceActivity, PresenceConfig, configured_application_id};
use tauri::{AppHandle, Manager};

use crate::state::AppState;

/// Returns whether this build can start presence.
pub(crate) fn available() -> bool {
    configured_application_id().is_some_and(|id| {
        let length = id.len();
        (15..=21).contains(&length) && id.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// Starts or stops presence to match the setting.
pub(crate) fn apply(app: &AppHandle, enabled: bool) {
    if enabled && available() {
        enable(app);
    } else {
        disable(app);
    }
}

/// Clears the presence after the client exits.
pub(crate) fn set_idle(app: &AppHandle) {
    let state = app.state::<AppState>();
    match state.presence.lock() {
        Ok(slot) => {
            if let Some(presence) = slot.as_ref() {
                presence.update(PresenceActivity::Idle);
            }
        }
        Err(error) => tracing::warn!(%error, "presence lock is poisoned"),
    }
}

fn enable(app: &AppHandle) {
    let state = app.state::<AppState>();
    let running = match state.presence.lock() {
        Ok(slot) => slot.is_some(),
        Err(error) => {
            tracing::warn!(%error, "presence lock is poisoned");
            return;
        }
    };
    if running {
        start_tail(app);
        return;
    }

    let Some(application_id) = configured_application_id() else {
        tracing::warn!("no Discord application identifier is configured");
        return;
    };
    let presence = match Presence::start(PresenceConfig::new(application_id)) {
        Ok(presence) => presence,
        Err(error) => {
            tracing::warn!(%error, "presence could not start");
            return;
        }
    };
    match state.presence.lock() {
        Ok(mut slot) => *slot = Some(presence),
        Err(error) => {
            tracing::warn!(%error, "presence lock is poisoned");
            return;
        }
    }
    start_tail(app);
}

fn start_tail(app: &AppHandle) {
    let state = app.state::<AppState>();
    let running = match state.tail.lock() {
        Ok(slot) => slot.is_some(),
        Err(error) => {
            tracing::warn!(%error, "activity lock is poisoned");
            return;
        }
    };
    if running {
        return;
    }

    let Some(tail) = LogTail::current_user() else {
        tracing::info!("no client log is available yet");
        return;
    };
    let handle = app.clone();
    let callback = move |event: ActivityEvent| {
        let activity = match event {
            ActivityEvent::Joined { .. } => PresenceActivity::InGame,
            ActivityEvent::Left => PresenceActivity::Idle,
            _ => return,
        };
        let state = handle.state::<AppState>();
        match state.presence.lock() {
            Ok(slot) => {
                if let Some(presence) = slot.as_ref() {
                    presence.update(activity);
                }
            }
            Err(error) => tracing::warn!(%error, "presence lock is poisoned"),
        }
    };
    match tail.follow(callback) {
        Ok(tail) => match state.tail.lock() {
            Ok(mut slot) => *slot = Some(tail),
            Err(error) => tracing::warn!(%error, "activity lock is poisoned"),
        },
        Err(error) => tracing::warn!(%error, "could not watch the client log"),
    }
}

fn disable(app: &AppHandle) {
    let state = app.state::<AppState>();
    let tail = match state.tail.lock() {
        Ok(mut slot) => slot.take(),
        Err(error) => {
            tracing::warn!(%error, "activity lock is poisoned");
            None
        }
    };
    if let Some(tail) = tail {
        tail.stop();
    }
    let presence = match state.presence.lock() {
        Ok(mut slot) => slot.take(),
        Err(error) => {
            tracing::warn!(%error, "presence lock is poisoned");
            None
        }
    };
    if let Some(presence) = presence {
        presence.stop();
    }
}
