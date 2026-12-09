# 0002: Forward a second launch over a local named pipe

Status: accepted, 2026-12-09.

## Context

A `roblox-player:` link starts a new process even when Ghoul is already running
in the tray. The game must launch from the resident instance so settings,
presence and update state stay consistent.

## Decision

The first instance owns a named mutex for the user session and a named pipe
server. A later instance writes its launch URI to the pipe and exits. The
server validates the URI before it starts a launch.

The pipe name includes the user name so that separate sessions do not collide.
The pipe accepts one message per connection and has a short timeout.

## Consequences

Forwarding depends on both instances running in the same session. A stale pipe
is removed by the next start. The first instance must process the message off
the UI thread.
