# 0006: Apply settings without a restart

Status: accepted, 2026-12-09.

## Context

The settings window changes the update channel, install location, presence,
and startup behavior. Requiring a restart for every change is slow, but some
settings only affect future actions.

## Decision

Saving validates every field, writes the TOML file through a temporary file,
and then applies the values that can change at runtime. Presence starts or
stops immediately, including its log tail. The sign-in entry is updated
immediately. The channel and install location apply to the next install. The
start-in-tray option applies to the next manual start.

An install location must be an absolute path. Saving a new location does not
move existing client files.

## Consequences

A failed sign-in update is reported after the settings file is saved. The next
start retries the entry. Presence may take a moment to connect, and a running
client is not affected by a channel change until the next install.
