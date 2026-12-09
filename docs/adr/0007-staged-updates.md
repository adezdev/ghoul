# 0007: Stage updates and install on the next start

Status: accepted, 2026-12-09.

## Context

Checking for updates must not delay a game launch or interrupt an install.
Installing an update immediately after a check would close Ghoul while a player
is using it, and an update check on a launch path would add a network delay.

## Decision

A normal start checks GitHub Releases in the background with a 5 second
timeout. A game link start skips the check. A newer release is downloaded and
verified, then stored under `%LOCALAPPDATA%\Ghoul\updates` with its version.
The next normal start checks again; if the same release is announced, it
installs the staged bytes. The Windows installer then closes and restarts
Ghoul.

Only one package is stored. A newer version replaces the previous package.
When the endpoint reports no update, stale staged files are removed.

## Consequences

An update needs two starts to apply: one to download and one to install. The
first start after an update is published does not show a prompt. Until a
signed release and `latest.json` are published, the check only logs a failure
at debug level.
