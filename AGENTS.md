# AGENTS.md

Ghoul is a Windows-only bootstrapper for the Roblox Player. It installs and
updates the official client, handles the `roblox-player:` protocol, launches
the game, and can show Discord presence. Author: adezdev.

## Non-goals

Ghoul never modifies the Roblox client. It does not inject code, patch or hook
the client, read process memory, modify client binaries, edit FastFlags, or
read or write `.ROBLOSECURITY` or any other credential. Ghoul downloads
official packages, verifies hashes, installs, launches, and reads log files.

Ghoul sends no telemetry. The only network traffic goes to Roblox deployment
endpoints, GitHub releases for updates, and local Discord IPC.

## Repo map

```
Cargo.toml                 workspace, shared package metadata, lints
xtask/                     repo automation: ci, check, release, setup, hooks
crates/ghoul-core/         domain types, config schema, errors; no I/O
crates/ghoul-deploy/       version lookup, manifest, download, verify, extract
crates/ghoul-platform/     registry, single instance, process launch; Windows only
crates/ghoul-activity/     client log tailing and event parsing
crates/ghoul-presence/     Discord rich presence
crates/ghoul-cli/          development binary that drives the pipeline
apps/desktop/              Svelte frontend
apps/desktop/src-tauri/    Tauri app crate
docs/architecture.md       design notes and verified service behavior
docs/adr/                  numbered decision records
```

Dependency direction is one way. `desktop` depends on every crate. `deploy`,
`activity`, `presence`, and `platform` depend on `core`. `core` depends on no
other internal crate. Every crate except `ghoul-platform` builds and tests on
any OS. Windows APIs stay inside `ghoul-platform` behind `cfg(windows)`.

## Commands

| Task | Command |
| --- | --- |
| Build | `cargo build --workspace` |
| Test | `cargo test --workspace` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Format | `cargo fmt --all` |
| Format check | `cargo fmt --all --check` |
| Docs | `RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps` |
| Dependencies | `cargo deny check` |
| Spelling | `typos` |
| Versions | `cargo xtask check` |
| Bindings | `cargo test -p ghoul-desktop export_bindings` |
| Frontend | `pnpm lint`, `pnpm check`, `pnpm test`, `pnpm build` in `apps/desktop` |
| Full gate | `cargo xtask ci` |
| Install hooks | `cargo xtask setup` |
| Release | `cargo xtask release --level auto` |
| Desktop build | `cargo xtask build --profile debug\|release\|all` |

`cargo xtask ci` runs the format check, clippy, tests, docs, `cargo deny
check`, `typos`, `cargo xtask check`, and the frontend checks when the app
exists. Treat a failing gate as a blocker for every commit.

`cargo xtask build --profile debug|release|all [--no-updater-artifacts]`
builds through `pnpm tauri build` and writes `dist/debug` and `dist/release`
with the executable, the NSIS installer, `SHA256SUMS`, and `build-info.txt`.
Release builds read the local signing key when it is present and otherwise
disable updater artifacts. Debug builds never produce updater artifacts. Do
not commit `dist/`.

The TypeScript IPC bindings in `apps/desktop/src/lib/bindings` are generated
from the Rust types by `ts-rs` and are not committed. `cargo test` writes them
before the frontend checks run.

## Commits

Conventional Commits 1.0.0, enforced by `.githooks/commit-msg` (wired via local
`core.hooksPath`, set up by `cargo xtask setup`).

- Format: `type(scope): subject`
- Types: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`,
  `chore`, `style`, `revert`
- Scopes: `core`, `deploy`, `platform`, `activity`, `presence`, `cli`,
  `desktop`, `ui`, `xtask`, `deps`, `repo`, `docs`, `release`
- Subject: imperative mood, lowercase, no trailing period, 50 characters
  target, 72 hard limit.
- Body when the why is not obvious: wrap at 72, explain motivation and
  tradeoffs, not a diff narration. Blank line between subject and body.
- Breaking changes: `!` after the scope and a `BREAKING CHANGE:` footer.
- One logical change per commit. Every commit builds and passes the full gate.
  No WIP commits, no "fix typo" follow-ups; use `git commit --fixup` with
  `git rebase -i --autosquash` before moving on. History stays linear on
  `main`.
- The hook rejects: wrong type or scope, subject too long, trailing period,
  any trailer other than `BREAKING CHANGE` and `Refs`, and any attribution
  string listed under "Never do".

The check lives in `xtask/src/commit.rs` and is unit tested there.

## Rust conventions

Follow the Rust API Guidelines, https://rust-lang.github.io/api-guidelines, as
binding. Review every public item against the checklist before commit.

- Edition 2024. `rustfmt` with `style_edition = "2024"`. Never hand-format and
  never fight the formatter.
- Naming per C-CASE, C-CONV, C-GETTER, C-ITER and C-WORD-ORDER. No `get_`
  prefix on plain getters.
- Implement common traits eagerly: `Debug`, `Clone`, `PartialEq`, `Eq`,
  `Hash`, `Default` where they make sense. Prefer `Send + Sync` types.
- Error types implement `std::error::Error` through `thiserror`, are
  meaningful, and do not hide context.
- Document every public item. First line is one sentence in the third person.
  Add `# Errors`, `# Panics`, and `# Safety` where they apply. Use intra-doc
  links.
- Use newtypes for distinct concepts such as version hashes, channel names and
  package names. Validate in constructors. Keep struct fields private.
- Mark public enums and error types that may grow as `#[non_exhaustive]`.
- Keep the public API small. Default to `pub(crate)`.
- `#![forbid(unsafe_code)]` in every crate except `ghoul-platform`, where each
  `unsafe` block needs a `// SAFETY:` comment that states the invariant.
- Workspace lints: `clippy::all`, `clippy::pedantic`, `missing_docs`,
  `unreachable_pub`, `rust_2018_idioms`. The gate runs with `-D warnings`. Do
  not silence a lint without a written reason.
- No `unwrap`, `expect`, `todo!`, `unimplemented!`, or indexing that can panic
  outside tests. No `println!` or `dbg!`. Use `tracing`.
- `thiserror` in libraries. `anyhow` only at binary boundaries. Never discard
  an error silently.
- No blocking calls on the async runtime. Add explicit timeouts to network
  calls. Make loops cancellation-safe where it matters.
- Use `Path` and `PathBuf`. Handle non-UTF-8 paths on Windows. Never build
  paths by string concatenation.
- Test behavior, not implementation. Every bug fix gets a regression test.
  Parsers get property tests with `proptest`.
- Feature flags are additive.

## Writing style

Applies to code, comments, docs, UI copy and commit messages.

- No emoji. No em dashes. No marketing language: robust, seamless, powerful,
  blazing, leverage, comprehensive, delve, cutting-edge.
- Comments explain why, never what. No narration comments. No banner or
  divider comments. No commented-out code.
- Doc comments are factual and brief. First line is a single sentence summary
  in the third person, ending with a period.
- No placeholder `TODO` or `FIXME` without a concrete description of what is
  missing and why it is deferred.
- No speculative abstractions, unused code, dead feature flags, or README
  sections that say nothing.
- Names are precise and short. No `Manager`, `Helper`, `Util`, or `Handler`
  unless it is the domain term.
- README covers only what it is, install, build from source, layout, license,
  and disclaimer.

## Versioning and release

- Semantic Versioning 2.0.0. One lockstep version for the whole product.
- The version lives in `[workspace.package] version`. Every crate uses
  `version.workspace = true`. It is mirrored in
  `apps/desktop/src-tauri/tauri.conf.json`, the root `package.json`, and
  `apps/desktop/package.json`. Never edit a version by hand.
- While below `1.0.0`, breaking changes bump minor, and features and fixes
  bump patch.
- `CHANGELOG.md` is generated by `git-cliff` from Conventional Commits.
  Never hand-edit generated entries.
- `cargo xtask check` fails if a version location disagrees, if `Cargo.lock`
  is stale, or if the top changelog entry does not match the current version.
- `cargo xtask release --level auto|patch|minor|major` requires a clean tree
  and a green gate. It computes the next version from commits since the last
  tag, updates every version location, regenerates the changelog, commits
  `chore(release): vX.Y.Z`, and creates an annotated local tag `vX.Y.Z`. It
  never pushes. The version commit skips the pre-commit hook because the
  version bump makes that hook rebuild the running xtask executable; the gate
  and an in-process version check run before the commit.
- Cut a release after each phase that adds user-visible functionality. Tags
  stay local unless the user asks otherwise.
- Tags are never moved after they are pushed. The release tag message records
  the commit it names, and `target/tags.json` records the tag object id. The
  gate fails if a tag or its commit no longer matches the record or the
  version files at that commit. To fix a bad release, cut a new version; do not
  re-point the old tag.
- Update bundles are signed with the local key described in
  `docs/updater.md`. Never commit the key, its password, or a signature file.

## Definition of done

Every commit has a green `cargo xtask ci`, which runs:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps`
- `cargo deny check`
- `typos`
- `cargo xtask check`
- In `apps/desktop`: `pnpm lint`, `pnpm check`, `pnpm test`, `pnpm build`

The change matches the request exactly: paths, names, formats, and behavior.
Behavior that was not observed is reported as unverified.

## Never do

- Push, add a remote, open a PR, or touch CI secrets unless the owner asks for
  it in the current task. Never force push. Never delete or move a tag that
  exists on the remote: remote tags are immutable. Releases and tags stay
  local unless the owner asks.
- Amend or rewrite published history, or move, delete or re-create a release
  tag after it is pushed.
- Add attribution: `Co-authored-by`, `Signed-off-by`, "Generated with", tool
  names, or any mention of AI, an assistant, Claude, Codex or a model, in
  commits, code, comments, docs, headers, metadata or config.
- Add `unsafe` without a `// SAFETY:` comment that states the invariant.
- Silence a lint without a reason.
- Add a dependency without a one-line justification in the commit body.
- Commit generated artifacts, build output, logs, signing keys, or secrets.
- Modify the Roblox client, its binaries, its memory, FastFlags, or
  credentials.
- Add network calls other than Roblox deployment endpoints, GitHub releases
  for updates, and local Discord IPC.
