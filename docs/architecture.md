# Architecture

Ghoul is one executable with three entry paths: a URI launch from the
`roblox-player` protocol, a normal start that opens the settings window, and the
`--install` and `--uninstall` maintenance commands. A named mutex keeps one
instance alive. A second instance forwards its URI over a named pipe and exits.

## Crates

```
apps/desktop/src-tauri
  -> ghoul-core, ghoul-deploy, ghoul-platform, ghoul-activity, ghoul-presence

ghoul-deploy, ghoul-platform, ghoul-activity, ghoul-presence
  -> ghoul-core

ghoul-core
  -> no internal crate
```

`ghoul-core` holds typed values and configuration without I/O, so every crate
can use it in tests on any OS. `ghoul-deploy` keeps network access behind the
`DeploymentSource` trait. `ghoul-platform` is the only crate that calls Windows
APIs.

## Deployment

The client is installed under `%LOCALAPPDATA%\Ghoul\Versions\<version hash>`.
Each version directory is complete before it becomes current. Old versions are
removed after a successful update.

The deployment pipeline is:

1. resolve the current version for a channel;
2. fetch the package manifest for that version;
3. download packages concurrently with a bounded number of requests;
4. verify each package hash before extraction;
5. extract into the target directory, rejecting unsafe zip entries;
6. write the version marker and remove old versions.

All network calls have a connect timeout, an overall request timeout and a
bounded retry count.

## Single instance

The first instance holds a named mutex in the `Local` namespace and opens one
named pipe. A second instance validates its URI with the core parser, opens
the pipe, writes the URI and waits for a one byte acknowledgement. The
acknowledgement keeps the client connected until the server accepts the
connection, which removes a connect and close race. The server reads one URI
at a time and ignores invalid input.

Closing the guard sets a stop flag and writes a wake message to its own pipe,
because the server thread waits in a blocking connect. The server then drops
the pipe and the mutex handle.

## Registry integration

The `roblox-player` protocol lives under `HKCU\Software\Classes` and the
uninstall entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Ghoul`.
No administrator rights are used. Uninstall removes a key only when its command
points at the Ghoul executable, so a registration owned by another program or
by the official bootstrapper stays in place.

## Client activity

The client writes one log per session under `%LOCALAPPDATA%\Roblox\logs`, named
like `0.750.0.7502041_20261209T164449Z_Player_52EA7_last.log`. Ghoul tails the
newest file whose name contains `_Player_` and not `_CrashHandler_`.

Verified against client 0.750.0.7502041 on 2026-12-09:

- Join: `[FLog::Output] ! Joining game '<job id>' place <place id> at <address>`.
- Disconnect: `[FLog::Network] Time to disconnect replication data: <seconds>`.
- Return to the desktop: `[FLog::SingleSurfaceApp] leaveUGCGameInternal`.
- A teleport writes a disconnect before the next join. Ghoul emits a leave
  and then a join, which keeps the state correct without guessing.

The log line prefix carries a timestamp, sequence, thread and level; the parser
looks only for the stable markers above and ignores unknown lines. The tail
reads from the start so a client that is already running reports its current
place, and it switches to a new file when the client restarts.

## Verified service behavior

Checked on 2026-12-09 against the live service.

| Request | Result |
| --- | --- |
| `GET https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer/channel/LIVE` | 200, JSON `{"version":"0.750.0.7502041","clientVersionUpload":"version-70bb79661b974de9","bootstrapperVersion":""}` |
| `GET https://clientsettingscdn.roblox.com/v1/client-version/WindowsPlayer` | 200, same fields for the default channel |
| `GET https://setup.rbxcdn.com/version-70bb79661b974de9-rbxManifest.txt` | 200, alternating file path and md5 lines, no header |
| `GET https://setup.rbxcdn.com/version-70bb79661b974de9-rbxPkgManifest.txt` | 200, first line `v0`, then blocks of package name, md5, compressed size, uncompressed size |
| `GET https://setup-aws.rbxcdn.com/version-70bb79661b974de9-rbxPkgManifest.txt` | 200, same manifest |
| `GET https://setup-ak.rbxcdn.com/version-70bb79661b974de9-rbxPkgManifest.txt` | 200, same manifest |
| `GET https://setup.rbxcdn.com/version-70bb79661b974de9-content-terrain.zip` | 200, 4807 bytes, md5 `fe7b3ecee91e83f9fade72e8b0f4d47f` matches the manifest |
| `GET https://setup.rbxcdn.com/` | 403, the directory listing is not public |

`clientsettingscdn.roblox.com` and `clientsettings.roblox.com` both serve the
version endpoint. `setup.rbxcdn.com`, `setup-aws.rbxcdn.com` and
`setup-ak.rbxcdn.com` all serve manifests and packages.

The package manifest uses md5, so Ghoul verifies md5. Package URLs follow
`https://setup.rbxcdn.com/<version hash>-<package name>`. A download counts as
complete only when both the size and the digest match the manifest.

Some official packages do not use portable zip names. `content-configs.zip`
contains directory entries that start with a backslash (`\`) and files with
backslashes as separators. Extraction treats a backslash as a separator, drops
leading and trailing separators from directory entries, and still rejects any
entry with `..`, an absolute path, a drive prefix, a stream colon, a reserved
device name or a trailing dot or space.

The manifest mixes archives and plain files. `RobloxPlayerInstaller.exe` is a
13.8 MB executable, not a zip. Ghoul extracts names that end in `.zip` and
places every other package as a file in the version directory. A full live
install of 22 packages completed, and the result contained the same files as
the official version directory, including `RobloxPlayerBeta.exe` and
`RobloxPlayerInstaller.exe`.

Retries restart a package from the beginning. Resuming with a range request
is not used: a server may ignore the range and return the whole file, and the
package sizes stay modest. A failed attempt leaves a partial file that the
next attempt truncates. The three CDN hosts are tried in order; a later host
is used only when an earlier one fails before the body arrives, because a
partial body has already reached the sink.

## Decisions

- [0001](adr/0001-tauri-shell.md): Tauri 2 shell with a Svelte frontend.
- [0002](adr/0002-local-named-pipe.md): forward a second URI over a local named
  pipe.
