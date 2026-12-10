//! Local release automation.

use std::path::Path;

use anyhow::{Context, Result, bail};
use semver::Version;

use crate::version::{self, Level};

/// Commit categories since the last tag.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Changes {
    pub(crate) breaking: bool,
    pub(crate) feature: bool,
    pub(crate) fix: bool,
}

pub(crate) fn run(args: &[String]) -> Result<()> {
    let level = parse_level(args)?;
    let root = version::repo_root()?;
    ensure_clean(&root)?;
    crate::ci::run()?;

    let current = version::current(&root)?;
    let last_tag = last_tag(&root)?;
    let next = if let Some(tag) = &last_tag {
        let changes = changes_since(&root, tag)?;
        version::next(&current, level, changes)?
    } else {
        tracing::info!(%current, "no release tag yet; releasing the current version");
        current.clone()
    };
    if tag_exists(&root, &next)? {
        bail!("tag v{next} already exists");
    }

    version::write_all(&root, &next)?;
    crate::run_quiet(&root, "cargo", &["metadata", "--format-version", "1"])
        .context("refresh Cargo.lock")?;
    crate::run_tool(
        &root,
        "git-cliff",
        &["--tag", &format!("v{next}"), "--output", "CHANGELOG.md"],
        &[],
    )?;
    version::check()?;

    let mut paths: Vec<String> = ["Cargo.toml", "Cargo.lock", "CHANGELOG.md", "package.json"]
        .iter()
        .map(|path| (*path).to_string())
        .collect();
    for path in [
        "apps/desktop/package.json",
        "apps/desktop/src-tauri/tauri.conf.json",
    ] {
        if root.join(path).exists() {
            paths.push(path.to_string());
        }
    }
    let mut add = vec!["add".to_string(), "--".to_string()];
    add.extend(paths);
    let add_refs: Vec<&str> = add.iter().map(String::as_str).collect();
    crate::run_tool(&root, "git", &add_refs, &[])?;

    let message = format!("chore(release): v{next}");
    // The pre-commit hook would rebuild this running binary after the version
    // bump, and Windows locks a running executable. The gate and version
    // check above cover the release commit instead.
    crate::run_tool(
        &root,
        "git",
        &["commit", "--no-verify", "-m", &message],
        &[],
    )?;
    let commit = crate::git_output(&root, &["rev-parse", "HEAD"])?
        .trim()
        .to_string();
    let name = format!("v{next}");
    let message = crate::tags::message(&next, &commit);
    crate::run_tool(&root, "git", &["tag", "-a", &name, "-m", &message], &[])?;
    crate::tags::record(&root, &name)?;
    tracing::info!(version = %next, %commit, "released locally");
    Ok(())
}

fn parse_level(args: &[String]) -> Result<Level> {
    let mut level = Level::Auto;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--level" => {
                let value = iter.next().context("--level needs a value")?;
                level = match value.as_str() {
                    "auto" => Level::Auto,
                    "patch" => Level::Patch,
                    "minor" => Level::Minor,
                    "major" => Level::Major,
                    other => bail!("`{other}` is not a release level"),
                };
            }
            other => bail!("unknown argument `{other}`"),
        }
    }
    Ok(level)
}

fn ensure_clean(root: &Path) -> Result<()> {
    let status = crate::git_output(root, &["status", "--porcelain"])?;
    if !status.trim().is_empty() {
        bail!("working tree is not clean:\n{status}");
    }
    Ok(())
}

fn last_tag(root: &Path) -> Result<Option<String>> {
    let output = crate::git_output(root, &["tag", "--list", "--sort=-v:refname", "v*"])?;
    Ok(output
        .lines()
        .next()
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(ToString::to_string))
}

fn tag_exists(root: &Path, version: &Version) -> Result<bool> {
    let output = crate::git_output(root, &["tag", "--list", &format!("v{version}")])?;
    Ok(!output.trim().is_empty())
}

fn changes_since(root: &Path, tag: &str) -> Result<Changes> {
    let range = format!("{tag}..HEAD");
    let output = crate::git_output(root, &["log", &range, "--format=%x1e%B"])?;
    let mut changes = Changes::default();
    for message in output.split('\u{1e}') {
        let message = message.trim();
        if message.is_empty() {
            continue;
        }
        let subject = message.lines().next().unwrap_or_default().trim();
        if message.contains("BREAKING CHANGE:")
            || subject
                .split_once(':')
                .is_some_and(|(header, _)| header.ends_with('!'))
        {
            changes.breaking = true;
        }
        if subject.starts_with("feat") {
            changes.feature = true;
        }
        if subject.starts_with("fix") || subject.starts_with("perf") {
            changes.fix = true;
        }
    }
    Ok(changes)
}
