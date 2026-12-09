# Self-update

Ghoul checks for a new release on a normal start. A game link start skips the
check so a launch never waits for the network. The check has a 5 second
timeout. A downloaded update is verified with the updater signature, stored
under `%LOCALAPPDATA%\Ghoul\updates`, and installed on the next normal start.
The check runs in the background and never blocks the window or the tray.

The endpoint is
`https://github.com/adezdev/ghoul/releases/latest/download/latest.json`. The
manifest must contain a `windows-x86_64` entry with a URL and the matching
`.sig` contents. The updater trusts only releases signed by the configured public key.

## Keys

The public key is in `apps/desktop/src-tauri/tauri.conf.json`. The private key
was generated on this computer at:

```
%LOCALAPPDATA%\Ghoul\updater\ghoul.key
```

The key password is in `%LOCALAPPDATA%\Ghoul\updater\password.txt`. Both files
are outside the repository and must never be committed, copied into the tree,
or shared. `.gitignore` also excludes `*.key` and `*.pem` as a second guard.

Back up both files. If the private key or its password is lost, new releases
cannot be signed for existing installations. To rotate a key, replace the
public key in the configuration and ship a release signed with the old key
first.

## Signed build

Set the signing variables from the local files and build the bundle:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:LOCALAPPDATA\Ghoul\updater\ghoul.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content "$env:LOCALAPPDATA\Ghoul\updater\password.txt" -Raw
cd apps/desktop
pnpm tauri build
```

The NSIS and MSI bundles and their signatures are written under
`target/release/bundle`. Create `latest.json` from the signature file for the
bundle you publish:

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
a local commit and tag. Until a release with `latest.json` is published, the
startup check reaches GitHub, gets a 404, and logs a debug message.

The updater download verifies the signature against the public key before it
writes anything. A staged file is verified again before installation, so a
tampered file is never run.
