# Architecture

Ghoul is one executable with three entry paths: a URI launch from the
`roblox-player` protocol, a normal start that opens the settings window, and the
`--install` and `--uninstall` maintenance commands. A named mutex keeps one
instance alive. A second instance forwards its URI over a named pipe and exits.

On December 10, 2026, the repository history was rewritten once to correct the
commit identity before any published release or third-party use.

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
No administrator rights are used.

`--install` saves the current `roblox-player` and `roblox` keys before it
changes anything. The saved state is a whole key tree: every value with its
registry type and raw bytes, and every subkey. A key that does not exist is
saved as missing. The file is `handler-backup.txt` in the Ghoul data directory,
and it is written only when it is absent, so a repeated install keeps the
values from before the first install.

`--uninstall` reads that file and compares every key with the tree Ghoul wrote
at install time. When the key still matches, the saved tree is written back
exactly and a key that was missing before is deleted. When another program has
changed the handler since the install, Ghoul leaves the key alone and logs the
reason. The uninstall entry is removed only when its command points at this
executable. The saved file is removed after a restore.

The Game links setting on the Startup page calls the same code without the
uninstall entry. Turning it on saves the state and registers the handler,
turning it off restores the saved state.

Tests drive an in-memory registry backend through the `RegistryStore` trait.
They cover a fresh machine, an existing handler, a missing key, a handler that
another program took over between install and uninstall, a repeated install,
and the Game links toggle. No test writes the real registry.

## Checking the real protocol handler

The registry tests use an in-memory backend. The real handler is checked in
Windows Sandbox or a virtual machine, never on a working machine.

Windows Sandbox keeps every registry change inside a throwaway desktop and
removes it when the sandbox closes. Enable it in "Turn Windows features on or
off", restart, and open "Windows Sandbox".

1. Put the built `dist/debug` or `dist/release` folder in a folder that the
   sandbox can read, and start the sandbox.
2. Open a Command Prompt in that folder.
3. Record the current state: `reg query "HKCU\Software\Classes\roblox-player" /s`
   and `reg query "HKCU\Software\Classes\roblox" /s`. Both keys are missing in
   a fresh sandbox.
4. Run the executable and use Launch client once, so a game link has a client
   to start.
5. Run `ghoul-<version>-x64-<profile>.exe --install`. Check that
   `%LOCALAPPDATA%\Ghoul\handler-backup.txt` exists and that the `reg query`
   output from step 3 now names the Ghoul executable.
6. Open `roblox-player:1+launchmode:app` from the Run dialog. Ghoul must open
   and start the client.
7. Run `ghoul-<version>-x64-<profile>.exe --uninstall`. Check that both keys
   match step 3 again, that the uninstall entry is gone, and that
   `handler-backup.txt` is deleted.
8. Install the official Roblox player in the sandbox first, then repeat steps
   5 and 7. The official `roblox-player` command must come back after the
   uninstall.
9. Take the handler over between install and uninstall:
   `reg add "HKCU\Software\Classes\roblox-player\shell\open\command" /ve /d "\"C:\Other\app.exe\" \"%1\"" /f`
   then run `--uninstall`. Ghoul must keep the other command, log the reason,
   and still remove the uninstall entry.
10. Run `--install` twice. `handler-backup.txt` must still hold the values from
    before the first install.
11. Close the sandbox. Every registry change is discarded.

## Discord presence

Presence is opt-in and off by default. A dedicated worker thread owns the
Discord IPC connection, so the launch path never waits on Discord. The worker
connects when an activity is queued, retries an unavailable Discord client
every 15 seconds, clears the activity on idle, and clears it again before it
closes. A failed update drops the connection and reconnects on the next tick.

The activity shows `Playing Roblox` with `In a game` and the time since the
join. It does not show a game name because that would need a Roblox web API
call outside the deployment endpoints.

The Discord application identifier is read from `GHOUL_DISCORD_APP_ID` at
build time, with a runtime override for development. Without an identifier,
presence cannot start and the rest of Ghoul is unaffected.

## Portable mode

`--portable <dir>` or `GHOUL_HOME` replaces the data directory for one run.
The flag wins over the variable and the path is made absolute before use. The
settings file, installed client versions, logs, and updater state all live
under that directory.

Portable mode uses a disabled registry backend. Protocol registration,
uninstall entries, and the sign-in entry are never written. The management
modes are rejected. The single instance name appends a stable hash of the
normalized portable path, so it cannot collide with a normal instance or with
another portable directory. Normal mode keeps the existing paths and
registration behavior.

## Build output

`cargo xtask build --profile debug|release|all` builds through
`pnpm tauri build` and copies the executable and the NSIS installer to
`dist/<profile>`. Each folder gets `SHA256SUMS` and `build-info.txt`. The
command removes the previous folder before it starts and builds in a staging
folder, so a failed run does not leave a success-shaped directory.

The bundle targets NSIS only. Install mode is `currentUser`, so the installer
does not ask for administrator rights. The WebView2 install mode is
`downloadBootstrapper` with silent install: Windows 11 already has the runtime,
and this avoids adding about 127 MB for the offline installer. The tradeoff is
that a machine without WebView2 and without network access cannot finish the
install.

Release builds use the workspace release profile (fat LTO, `opt-level = "z"`,
stripped, aborting panics) and the static C runtime. Debug builds keep debug
assertions and webview devtools. The release build signs updater artifacts with
the local key when the files under `%LOCALAPPDATA%\Ghoul\updater` exist. The
key and its password are passed to the Tauri process through its environment
only. Missing key files or `--no-updater-artifacts` disable the artifacts for
that run. Debug builds never create them.

## Self-update

The updater plugin checks the GitHub release manifest on a normal start with a
5 second timeout. A game link start skips the check. A newer release is
downloaded in the background, verified against the configured public key, and
stored in `%LOCALAPPDATA%\Ghoul\updates`. The next normal start checks again
and installs the staged package; the Windows installer then closes and
restarts Ghoul. Stale packages are removed when the endpoint reports no
update. The private signing key stays outside the repository; see
`docs/updater.md`.

## Release tags

A release tag names one commit for good. `cargo xtask check` walks every local
`vX.Y.Z` tag and reads its files from the tagged commit, not from the working
tree. The workspace version in `Cargo.toml`, the version in the root
`package.json`, `apps/desktop/package.json` and
`apps/desktop/src-tauri/tauri.conf.json`, and the top `CHANGELOG.md` entry must
all equal `X.Y.Z`. A version file that the tagged commit does not have, such as
the desktop manifest in v0.1.0, is skipped.

The same check proves that no tag was moved. New tags carry the release commit
in their message (`commit <id>`), and `cargo xtask release` writes the tag's
object id and commit to `target/tags.json`, which is not committed. A tag whose
object id or commit differs from the record, or from the commit in its message,
fails the gate. A tag seen for the first time is recorded as a baseline.

The rule is that tags are never moved after they are pushed. To fix a bad
release, cut a new version.

Pushing is a separate step that needs an explicit request from the owner in
the current task. A push never uses `--force`, never deletes or moves a tag
that exists on the remote, and never deletes a remote branch. Remote tags are
immutable: a tag that is already on the remote is never moved to another
commit.

## Settings

The settings window edits the versioned TOML file through the desktop state.
Saving validates the channel and requires an absolute install path, writes a
temporary file, flushes it, and renames it over the old file. The in-memory
settings change only after the rename succeeds.

Presence and its log tail start together when the setting is enabled and stop
together when it is disabled. The client-exit monitor clears presence even
when the client stops without a leave line. The sign-in entry lives in the
current user's Run key under the value name `Ghoul` and is removed only when
it points at the running executable.

The channel and install location apply to the next install. Start in the tray
applies to the next manual start. Game links always open the launch window.

## Desktop shell

The Tauri application creates both windows on demand. The home window is
created for a plain start or from the tray, and the launch window is created
for a protocol launch. Closing either window destroys its webview; the process
stays alive in the tray. The tray menu can reopen the home window or exit.

`--install` and `--uninstall` are handled before the GUI starts. A plain start
opens the home window. A launch link either starts the launch window or, when
another instance holds the mutex, is forwarded and this process exits.

The launch pipeline installs the client version for the selected channel, with
a channel field in the link taking precedence for that launch, then starts
`RobloxPlayerBeta.exe` with one argument. See "Launch arguments" below.

The frontend calls Rust through four commands: application details, play,
splash ready and quit. TypeScript types are generated by `ts-rs`, so the
contract cannot drift. The capability file allows window controls and events,
and the CSP allows only local assets and the Tauri IPC.

## Launch arguments

Ghoul passes exactly one argument to `RobloxPlayerBeta.exe`. A game link is
passed unchanged, because the client parses the URI itself. A launch with no
game link passes `roblox-player:1+launchmode:app`, which opens the client's
home experience. The builder is `ghoul_core::launch::client_arguments`.

Checked on 2026-12-10 with client 0.750.0.7502041. The client was copied from
`%LOCALAPPDATA%\Roblox\Versions\version-70bb79661b974de9` into a temporary
folder and started three times, and the same client was started through a
portable Ghoul build with the `Launch client` action. Every start showed a
window titled `Roblox` that was still running 20 seconds later.

| Arguments | Result |
| --- | --- |
| none | Window opened, process alive |
| `--app` | Window opened, process alive |
| `roblox-player:1+launchmode:app` | Window opened, process alive |

A game link pass through was checked earlier: a `roblox-player:` link reached
the client unchanged.

Bloxstrap's wiki, "A deep dive on how the Roblox bootstrapper works", describes
the same model. The web site sends `roblox-player:1+launchmode:app` to open the
client without a game. The old launcher turned that URI into
`--app --rloc en_us --gloc en_us`; since Bloxstrap 2.6.0 the URI goes straight
to `RobloxPlayerBeta.exe`. Ghoul follows the current model and sends the URI.

Ghoul picks the URI form over the two flag forms for three reasons. It is the
form the current client receives from the protocol handler. It carries no
launch ticket. It is the same shape as a game launch, so one code path builds
both.

The report that a launch with no arguments exits with code 1 did not reproduce
on this machine with this client version. The app link is sent anyway, so the
Launch action asks for the home experience in the documented way.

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
