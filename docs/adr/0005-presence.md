# 0005: Opt-in Discord presence in a worker thread

Status: accepted, 2026-12-09.

## Context

Discord rich presence is useful to some players, but Discord may not run, may
restart, or may answer slowly. Presence must never delay or fail a launch, and
Ghoul must not add network traffic beyond local Discord IPC.

## Decision

Presence is off by default and starts only when the desktop app enables it. A
worker thread owns the connection, receives activity changes through a
channel, and retries a failed connection every 15 seconds. The public update
call only queues a message.

The activity is fixed text plus a start timestamp. It does not look up the
game name, which would need a Roblox web API call outside the allowed
deployment endpoints. The Discord application identifier is a build input
through `GHOUL_DISCORD_APP_ID`, with a runtime override for development.

Stopping the session closes the IPC connection. Dropping a session does not
wait for a slow pipe, so application exit never hangs on Discord.

## Consequences

Players see Ghoul as the activity application and cannot see which place they
are in. A Discord restart is followed within one retry interval. A build
without an application identifier has no presence and no error beyond a log
entry.
