# 0008: Portable mode for test builds

Status: accepted, 2026-12-09.

## Context

Ghoul can register a protocol handler, an uninstall entry, and a sign-in entry.
Running a development build on a daily machine must not change those entries or
the normal `%LOCALAPPDATA%\Ghoul` data.

## Decision

`--portable <dir>` selects a data directory for one run. `GHOUL_HOME` does the
same when the flag is absent; the flag wins. A relative directory is resolved
to an absolute path before use.

In portable mode every Ghoul file lives under that directory: settings,
client versions, logs, downloaded updates, and the pending update marker. The
registry backend is replaced by a disabled implementation, so no code path can
write the protocol handler, uninstall entry, or sign-in entry. `--install` and
`--uninstall` return a clear error and a dialog. The settings window shows the
directory and disables the sign-in option.

The instance name keeps the normal name and adds a stable hash of the
normalized portable path. Two portable instances with different directories,
or one portable and one normal instance, do not share a mutex or pipe.

Without the flag or variable, paths and system integration are unchanged.

## Consequences

Portable builds cannot open links from the browser and do not start when the
user signs in. A game link can still be passed as a command line argument. The
portable directory can be deleted to remove all data from the test.
