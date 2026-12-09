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

All network calls have a timeout and retries with resume where the server
supports range requests.

## Verified service behavior

Checked on 2026-12-09 against the live service.

| Request | Result |
| --- | --- |
| `GET https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer/channel/LIVE` | 200, JSON `{"version":"0.750.0.7502041","clientVersionUpload":"version-70bb79661b974de9","bootstrapperVersion":""}` |
| `GET https://clientsettingscdn.roblox.com/v1/client-version/WindowsPlayer` | 200, same fields for the default channel |
| `GET https://setup.rbxcdn.com/version-70bb79661b974de9-rbxManifest.txt` | 200, alternating file path and md5 lines, no header |
| `GET https://setup.rbxcdn.com/version-70bb79661b974de9-rbxPkgManifest.txt` | 200, first line `v0`, then blocks of package name, md5, compressed size, uncompressed size |
| `GET https://setup.rbxcdn.com/` | 403, the directory listing is not public |

The package manifest uses md5, so Ghoul verifies md5. Package URLs follow
`https://setup.rbxcdn.com/<version hash>-<package name>`.

## Decisions

- [0001](adr/0001-tauri-shell.md): Tauri 2 shell with a Svelte frontend.
- [0002](adr/0002-local-named-pipe.md): forward a second URI over a local named
  pipe.
