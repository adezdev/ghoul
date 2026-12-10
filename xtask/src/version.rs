//! Version locations, consistency checks and version bumping.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use semver::Version;

use crate::release::Changes;

/// Release level requested on the command line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Level {
    Auto,
    Patch,
    Minor,
    Major,
}

/// Returns the repository root.
pub(crate) fn repo_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("xtask manifest has no parent directory")
}

/// Reads the workspace version from the root manifest.
pub(crate) fn current(root: &Path) -> Result<Version> {
    let text = fs::read_to_string(root.join("Cargo.toml")).context("read Cargo.toml")?;
    workspace_version(&text).context("Cargo.toml has no valid [workspace.package] version")
}

/// Returns the `[workspace.package]` version in a manifest.
pub(crate) fn workspace_version(text: &str) -> Option<Version> {
    let mut in_section = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == "[workspace.package]";
            continue;
        }
        if in_section {
            let Some(rest) = trimmed.strip_prefix("version") else {
                continue;
            };
            let Some(value) = rest.trim_start().strip_prefix('=') else {
                continue;
            };
            return Version::parse(value.trim().trim_matches('"')).ok();
        }
    }
    None
}

fn set_workspace_version(text: &str, version: &Version) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut in_section = false;
    let mut replaced = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == "[workspace.package]";
            out.push_str(line);
            continue;
        }
        if in_section
            && !replaced
            && let Some(rest) = trimmed.strip_prefix("version")
            && rest.trim_start().starts_with('=')
        {
            let indent = &line[..line.len() - line.trim_start().len()];
            let newline = if line.ends_with('\n') { "\n" } else { "" };
            out.push_str(indent);
            out.push_str("version = \"");
            out.push_str(&version.to_string());
            out.push('"');
            out.push_str(newline);
            replaced = true;
            continue;
        }
        out.push_str(line);
    }
    if !replaced {
        bail!("Cargo.toml has no [workspace.package] version to write");
    }
    Ok(out)
}

fn json_version(path: &Path) -> Result<Version> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    json_version_from(&text, &path.display().to_string())
}

/// Reads the `version` field of a JSON file from its text.
pub(crate) fn json_version_from(text: &str, label: &str) -> Result<Version> {
    let value: serde_json::Value =
        serde_json::from_str(text).with_context(|| format!("parse {label}"))?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_str)
        .with_context(|| format!("{label} has no string version"))?;
    Version::parse(version).with_context(|| format!("{label} version is not semver"))
}

fn write_json_version(path: &Path, old: &Version, new: &Version) -> Result<()> {
    if old == new {
        return Ok(());
    }
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let old_fragment = format!("\"version\": \"{old}\"");
    let new_fragment = format!("\"version\": \"{new}\"");
    let updated = text.replacen(&old_fragment, &new_fragment, 1);
    if updated == text {
        bail!("{} has no version field to write", path.display());
    }
    fs::write(path, updated).with_context(|| format!("write {}", path.display()))
}

pub(crate) fn changelog_top(text: &str) -> Option<Version> {
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("## [") else {
            continue;
        };
        let Some(end) = rest.find(']') else {
            continue;
        };
        let label = &rest[..end];
        if label.eq_ignore_ascii_case("unreleased") {
            return None;
        }
        return Version::parse(label.trim_start_matches('v')).ok();
    }
    None
}

/// Writes the version to every location, creating only files that exist.
pub(crate) fn write_all(root: &Path, version: &Version) -> Result<()> {
    let old = current(root)?;
    let cargo_path = root.join("Cargo.toml");
    let text = fs::read_to_string(&cargo_path).context("read Cargo.toml")?;
    fs::write(&cargo_path, set_workspace_version(&text, version)?).context("write Cargo.toml")?;

    let package_path = root.join("package.json");
    write_json_version(&package_path, &old, version)?;

    for path in [
        root.join("apps/desktop/package.json"),
        root.join("apps/desktop/src-tauri/tauri.conf.json"),
    ] {
        if path.exists() {
            write_json_version(&path, &old, version)?;
        }
    }
    Ok(())
}

/// Checks every version location, the lockfile and the changelog.
pub(crate) fn check() -> Result<()> {
    let root = repo_root()?;
    let version = current(&root)?;

    let package_version = json_version(&root.join("package.json"))?;
    if package_version != version {
        bail!("package.json is {package_version}, workspace is {version}");
    }
    for path in [
        root.join("apps/desktop/package.json"),
        root.join("apps/desktop/src-tauri/tauri.conf.json"),
    ] {
        if !path.exists() {
            continue;
        }
        let found = json_version(&path)?;
        if found != version {
            bail!("{} is {found}, workspace is {version}", path.display());
        }
    }

    crate::run_quiet(
        &root,
        "cargo",
        &["metadata", "--locked", "--format-version", "1"],
    )
    .context("Cargo.lock is stale; run cargo metadata and commit the lockfile")?;

    let changelog = fs::read_to_string(root.join("CHANGELOG.md")).context("read CHANGELOG.md")?;
    if let Some(top) = changelog_top(&changelog)
        && top != version
    {
        bail!("top changelog entry is {top}, workspace is {version}");
    }

    crate::tags::check()?;
    tracing::info!(%version, "versions consistent");
    Ok(())
}

/// Computes the next version from a release level and recent commits.
pub(crate) fn next(current: &Version, level: Level, changes: Changes) -> Result<Version> {
    let mut next = current.clone();
    match level {
        Level::Auto => {
            if changes.breaking {
                if current.major == 0 {
                    next.minor += 1;
                    next.patch = 0;
                } else {
                    next.major += 1;
                    next.minor = 0;
                    next.patch = 0;
                }
            } else if changes.feature || changes.fix {
                next.patch += 1;
            } else {
                bail!(
                    "no feat, fix or perf commits since the last tag; pass --level to release anyway"
                );
            }
        }
        Level::Patch => next.patch += 1,
        Level::Minor => {
            next.minor += 1;
            next.patch = 0;
        }
        Level::Major => {
            next.major += 1;
            next.minor = 0;
            next.patch = 0;
        }
    }
    next.pre = semver::Prerelease::EMPTY;
    next.build = semver::BuildMetadata::EMPTY;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::{Level, changelog_top, next, set_workspace_version, workspace_version};
    use crate::release::Changes;
    use semver::Version;

    fn version(text: &str) -> Version {
        Version::parse(text).expect("test version parses")
    }

    #[test]
    fn reads_the_workspace_version() {
        let manifest = "[workspace.package]\nversion = \"1.2.3\"\n\n[other]\nversion = \"9.9.9\"\n";
        assert_eq!(workspace_version(manifest), Some(version("1.2.3")));
    }

    #[test]
    fn leaves_other_tables_alone() {
        let manifest =
            "[package]\nversion = \"9.9.9\"\n\n[workspace.package]\nversion = \"1.2.3\"\n";
        let updated = set_workspace_version(manifest, &version("2.0.0")).expect("write version");
        assert!(updated.contains("[workspace.package]\nversion = \"2.0.0\""));
        assert!(updated.contains("[package]\nversion = \"9.9.9\""));
    }

    #[test]
    fn auto_bumps_patch_for_a_feature() {
        let changes = Changes {
            feature: true,
            ..Changes::default()
        };
        assert_eq!(
            next(&version("0.1.0"), Level::Auto, changes).expect("next version"),
            version("0.1.1")
        );
    }

    #[test]
    fn auto_bumps_minor_for_breaking_below_one() {
        let changes = Changes {
            breaking: true,
            feature: true,
            ..Changes::default()
        };
        assert_eq!(
            next(&version("0.1.2"), Level::Auto, changes).expect("next version"),
            version("0.2.0")
        );
    }

    #[test]
    fn explicit_levels_are_literal() {
        let changes = Changes::default();
        assert_eq!(
            next(&version("0.1.2"), Level::Patch, changes).expect("patch"),
            version("0.1.3")
        );
        assert_eq!(
            next(&version("0.1.2"), Level::Minor, changes).expect("minor"),
            version("0.2.0")
        );
        assert_eq!(
            next(&version("0.1.2"), Level::Major, changes).expect("major"),
            version("1.0.0")
        );
    }

    #[test]
    fn reads_the_top_changelog_entry() {
        let changelog = "# Changelog\n\n## [0.2.1] - 2026-01-01\n### Added\n";
        assert_eq!(changelog_top(changelog), Some(version("0.2.1")));
    }

    #[test]
    fn writing_the_same_json_version_is_a_no_op() {
        let path = std::env::temp_dir().join(format!("ghoul-version-{}.json", std::process::id()));
        let text = "{\n  \"version\": \"0.1.0\"\n}\n";
        std::fs::write(&path, text).expect("write temp json");
        super::write_json_version(&path, &version("0.1.0"), &version("0.1.0"))
            .expect("same version is accepted");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read temp json"),
            text
        );
        std::fs::remove_file(&path).expect("remove temp json");
    }
}
