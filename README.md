# Ghoul

Ghoul is an unofficial Windows bootstrapper for the Roblox Player. It installs
and updates the official client, handles the `roblox-player:` protocol, launches
the game, and can show Discord presence. Ghoul does not modify the client.

## Install

No release is published yet. Ghoul is built from source below until the first
tagged release appears.

## Build from source

Requirements: Windows 10 or newer, Rust 1.97.1 with the MSVC toolchain, Visual
Studio Build Tools with the C++ workload, Node.js 22 or newer, pnpm 11, and
WebView2 (included with Windows 11).

```sh
cargo xtask setup
pnpm install
cargo build --workspace
cargo xtask ci
```

The desktop app lives in `apps/desktop` and builds with `pnpm tauri build`.

## Layout

```
crates/ghoul-core       domain types, configuration schema, errors
crates/ghoul-deploy     version lookup, manifests, download, verify, extract
crates/ghoul-platform   registry, single instance, launch, shortcuts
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
