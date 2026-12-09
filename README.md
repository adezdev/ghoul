# Ghoul

Ghoul is an unofficial Windows bootstrapper for the Roblox Player. It installs
and updates the official client, handles the `roblox-player:` protocol, launches
the game, and can show Discord presence. Ghoul does not modify the client.

## Install

Ghoul is not published yet. Local tags exist for development, but there is no
public release or update feed.

Build it from source, then run the install mode once:

```sh
.\target\release\ghoul.exe --install
```

This registers `roblox-player` links and adds an entry under Installed apps for
the current user. Start `ghoul.exe` normally to change settings. The app stays
in the tray when its window closes. To remove the registry entries, run:

```sh
.\target\release\ghoul.exe --uninstall
```

### Portable mode

Portable mode keeps settings, client files, logs, and update state under one
directory. It leaves the system protocol handler and uninstall entry unchanged.

```sh
.\target\release\ghoul.exe --portable C:\GhoulTest
```

`GHOUL_HOME` sets the same directory when the flag is absent. `--install` and
`--uninstall` are rejected in this mode. Each portable directory has its own
single instance name.

## Build from source

Requirements: Windows 10 or newer, Rust 1.90 or newer with the MSVC toolchain
(the pinned toolchain is 1.97.1), Visual Studio Build Tools with the C++
workload, Node.js 22 or newer, pnpm 11, and WebView2 (included with Windows 11).

```sh
cargo xtask setup
pnpm install
cargo build --workspace
cargo xtask ci
```

Build the desktop app and collect its artifacts with:

```sh
cargo xtask build --profile all
```

`--profile` takes `debug`, `release`, or `all`. The command builds the Tauri
app, writes `ghoul-<version>-x64-<profile>.exe` and
`ghoul-<version>-x64-<profile>-setup.exe` to `dist/debug` or `dist/release`,
and adds `SHA256SUMS` and `build-info.txt` there. Debug builds have webview
devtools and debug logs. Release builds read the local signing key from
`%LOCALAPPDATA%\Ghoul\updater` to sign updater artifacts, or disable them when
`--no-updater-artifacts` is passed or the key files are missing. The installers
are NSIS, install for the current user, and download the WebView2 bootstrapper
when the runtime is absent. The private key must never be committed.

## Layout

```
crates/ghoul-core       domain types, configuration schema, errors
crates/ghoul-deploy     version lookup, manifests, download, verify, extract
crates/ghoul-platform   registry, single instance, process launch
crates/ghoul-activity   client log tailing and event parsing
crates/ghoul-presence   Discord rich presence
crates/ghoul-cli        command line pipeline driver
apps/desktop            Tauri shell and Svelte settings UI
xtask                   repository automation
```

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your
option. See `LICENSE-APACHE` and `LICENSE-MIT`.

## Disclaimer

Ghoul is unofficial and not affiliated with, endorsed by, or sponsored by
Roblox Corporation. Roblox is a trademark of Roblox Corporation.
