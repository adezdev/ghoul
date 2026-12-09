# 0002: Forward a second launch over a local named pipe

Status: accepted, 2026-12-09.

## Context

A `roblox-player:` link starts a new process even when Ghoul is already running
in the tray. The game must launch from the resident instance so settings,
presence and update state stay consistent.

## Decision

The first instance owns a named mutex and one named pipe. A later instance
writes its launch URI to the pipe and waits for a one byte acknowledgement
before it exits. The acknowledgement keeps the connection open until the
server accepts it, which avoids a close before connect race.

The mutex name uses the `Local` namespace. The pipe name includes the user name
so separate sessions do not collide. The server waits in a blocking connect,
so the guard wakes it with a local write when the server stops.

## Consequences

Forwarding depends on both instances running in the same session. A stale pipe
disappears with the process. The first instance processes messages on a
dedicated thread and never blocks the UI. The client waits at most two seconds
for the acknowledgement.
