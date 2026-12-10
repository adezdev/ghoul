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

/// Starts or stops presence and activity tracking to match the settings.
pub(crate) fn apply(app: &AppHandle, presence_enabled: bool, activity_enabled: bool) {
    if presence_enabled && available() {
        enable_presence(app);
    } else {
        disable_presence(app);
    }
    if presence_enabled || activity_enabled {
        start_tail(app);
    } else {
        stop_tail(app);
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

fn enable_presence(app: &AppHandle) {
    let state = app.state::<AppState>();
    let running = match state.presence.lock() {
        Ok(slot) => slot.is_some(),
        Err(error) => {
            tracing::warn!(%error, "presence lock is poisoned");
            return;
        }
    };
    if running {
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
        Err(error) => tracing::warn!(%error, "presence lock is poisoned"),
    }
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
        let (activity, place) = match event {
            ActivityEvent::Joined { place_id, .. } => {
                (PresenceActivity::InGame, Some(place_id.get()))
            }
            ActivityEvent::Left => (PresenceActivity::Idle, None),
            _ => return,
        };
        let state = handle.state::<AppState>();
        state.session_place(place);
        crate::state::notify(&handle);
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

fn stop_tail(app: &AppHandle) {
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
    state.session_place(None);
}

fn disable_presence(app: &AppHandle) {
    let state = app.state::<AppState>();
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
