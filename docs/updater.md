# Self-update

Ghoul checks for an application update in the background on a normal start.
A game link start skips the automatic check. You can also check from About.
The feed request has a five-second timeout, including reading the response.

The endpoint is
`https://github.com/adezdev/ghoul/releases/latest/download/latest.json`.
Ghoul requests this URL anonymously. GitHub can return HTTP 404 when the
release or asset is missing or when the repository is private. For any feed
404, About and the footer show “No updates published.” Ghoul handles the
response directly, so Tauri's feed checker does not log the 404 as an error.
Other unexpected HTTP statuses, connection failures, timeouts, and invalid
feed responses show errors in About.

HTTP 204 or a valid manifest for the installed version or an older release
reports that Ghoul is up to date and clears any staged update. A 404 leaves
staged files in place. For a newer release, Tauri resolves the installer URL
and signature from the manifest. The download has a five-minute timeout.
Tauri verifies the installer against the configured public key and requires
the signature to name the version announced in the feed. Ghoul stages the
verified bytes in the `updates` subdirectory of its data directory. This is
`%LOCALAPPDATA%\Ghoul\updates` in normal mode and `<dir>\updates` in portable
mode. The next check that announces the same version installs the staged
package after Tauri verifies it again. Signature failures are reported in
About.

## Keys

The public key is in `apps/desktop/src-tauri/tauri.conf.json`. The private key
was generated on this computer at:

```
%LOCALAPPDATA%\Ghoul\updater\ghoul.key
```

The key password is in `%LOCALAPPDATA%\Ghoul\updater\password.txt`. Both files
are outside the repository and must never be committed, copied into the tree,
or shared. `.gitignore` also excludes `*.key` and `*.pem` as a second guard.

Back up both files. If the private key or its password is lost, new packages
cannot be signed for installations that trust that key.

## Signed build

Build the signed release on Windows:

```powershell
cargo xtask build --profile release
```

The build reads the local signing files and disables updater artifacts if
they are missing. Debug builds always disable updater artifacts. With signing
enabled, the NSIS installer and its signature are under
`target/release/bundle/nsis`. Create `latest.json` with the URL of the signed
installer and the contents of its `.sig` file:

```json
{
  "version": "0.1.3",
  "notes": "",
  "pub_date": "2026-12-09T00:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "contents of the .sig file",
      "url": "https://github.com/adezdev/ghoul/releases/download/v0.1.3/Ghoul_0.1.3_x64-setup.exe"
    }
  }
}
```

Publishing a GitHub release is a manual step. `cargo xtask release` only makes
a local commit and tag. The configured feed and the installer asset must be
accessible without GitHub authentication for installed copies to update.
