//! Release tag checks.
//!
//! Every `vX.Y.Z` tag must point at the commit that carries that version in
//! `Cargo.toml`, the `package.json` files, `tauri.conf.json` and the top
//! `CHANGELOG.md` entry. A tag must also keep the object it was created with,
//! so a moved tag fails instead of silently naming different code.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use semver::Version;

use crate::version;

/// The file under `target/` that records the object of every checked tag.
const RECORD_PATH: &str = "target/tags.json";

/// Version files that must agree with the tag, when the tagged commit has
/// them.
const VERSION_FILES: [&str; 3] = [
    "package.json",
    "apps/desktop/package.json",
    "apps/desktop/src-tauri/tauri.conf.json",
];

/// The object id a tag was created with.
#[derive(Clone, Debug, Eq, PartialEq)]
struct TagRecord {
    object: String,
    commit: String,
}

/// Builds the annotated tag message that names the release commit.
pub(crate) fn message(version: &Version, commit: &str) -> String {
    format!("v{version}\n\ncommit {commit}\n")
}

/// Records the current object of one tag, so a later check can detect a move.
pub(crate) fn record(root: &Path, tag: &str) -> Result<()> {
    let mut records = read_records(root)?;
    records.insert(tag.to_string(), current_record(root, tag)?);
    write_records(root, &records)
}

/// Checks every local release tag against its commit and its recorded object.
///
/// A tag seen for the first time is recorded as a baseline. A tag whose
/// object or commit differs from its record fails the check.
pub(crate) fn check() -> Result<()> {
    let root = version::repo_root()?;
    let known = read_records(&root)?;
    let mut records = known.clone();
    let mut checked = 0_usize;

    for tag in tag_names(&root)? {
        let Some(expected) = tag_version(&tag) else {
            tracing::warn!(%tag, "skipping a tag that is not a release version");
            continue;
        };
        let current = current_record(&root, &tag)?;

        if let Some(message) = tag_message(&root, &tag)?
            && let Some(recorded) = recorded_commit(&message)
            && !current.commit.starts_with(&recorded)
        {
            bail!(
                "tag {tag} was moved: its message records commit {recorded}, but it points at {}",
                current.commit
            );
        }

        if let Some(record) = known.get(&tag)
            && let Some(problem) = moved(&tag, record, &current)
        {
            bail!("{problem}");
        } else if !known.contains_key(&tag) {
            records.insert(tag.clone(), current.clone());
        }

        check_versions(&root, &tag, &expected, &current.commit)?;
        checked += 1;
    }

    write_records(&root, &records)?;
    tracing::info!(tags = checked, "release tags consistent");
    Ok(())
}

/// Returns the version a release tag names.
fn tag_version(tag: &str) -> Option<Version> {
    Version::parse(tag.strip_prefix('v')?).ok()
}

/// Reads the commit id recorded in an annotated tag message.
fn recorded_commit(message: &str) -> Option<String> {
    for line in message.lines() {
        let line = line.trim();
        let Some(rest) = line
            .strip_prefix("commit ")
            .or_else(|| line.strip_prefix("commit: "))
        else {
            continue;
        };
        let id = rest.trim();
        if (7..=40).contains(&id.len()) && id.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(id.to_ascii_lowercase());
        }
    }
    None
}

/// Describes how a tag differs from its record, or returns `None` when it
/// matches.
fn moved(tag: &str, record: &TagRecord, current: &TagRecord) -> Option<String> {
    if record.object != current.object {
        return Some(format!(
            "tag {tag} was moved: recorded object {}, current object {}",
            record.object, current.object
        ));
    }
    if record.commit != current.commit {
        return Some(format!(
            "tag {tag} was moved: recorded commit {}, current commit {}",
            record.commit, current.commit
        ));
    }
    None
}

/// Checks the version locations of one tagged commit.
fn check_versions(root: &Path, tag: &str, expected: &Version, commit: &str) -> Result<()> {
    let manifest = show_file(root, tag, "Cargo.toml")?
        .with_context(|| format!("tag {tag} has no Cargo.toml"))?;
    let found = version::workspace_version(&manifest)
        .with_context(|| format!("tag {tag} has no [workspace.package] version"))?;
    if found != *expected {
        bail!("tag {tag} points at {commit}, where Cargo.toml is {found}");
    }

    for path in VERSION_FILES {
        let Some(text) = show_file(root, tag, path)? else {
            continue;
        };
        let found = version::json_version_from(&text, path)?;
        if found != *expected {
            bail!("tag {tag} points at {commit}, where {path} is {found}");
        }
    }

    let changelog = show_file(root, tag, "CHANGELOG.md")?
        .with_context(|| format!("tag {tag} has no CHANGELOG.md"))?;
    match version::changelog_top(&changelog) {
        Some(top) if top == *expected => Ok(()),
        Some(top) => bail!("tag {tag} points at {commit}, where the top changelog entry is {top}"),
        None => bail!("tag {tag} points at {commit}, where CHANGELOG.md has no released entry"),
    }
}

fn tag_names(root: &Path) -> Result<Vec<String>> {
    let output = crate::git_output(root, &["tag", "--list", "v*", "--sort=v:refname"])?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(ToString::to_string)
        .collect())
}

fn current_record(root: &Path, tag: &str) -> Result<TagRecord> {
    Ok(TagRecord {
        object: rev_parse(root, &format!("refs/tags/{tag}"))?,
        commit: rev_parse(root, &format!("{tag}^{{commit}}"))?,
    })
}

fn rev_parse(root: &Path, reference: &str) -> Result<String> {
    Ok(crate::git_output(root, &["rev-parse", reference])?
        .trim()
        .to_string())
}

/// Returns the annotated tag message, or `None` for a lightweight tag.
fn tag_message(root: &Path, tag: &str) -> Result<Option<String>> {
    let reference = format!("refs/tags/{tag}");
    let kind = crate::git_output(root, &["cat-file", "-t", &reference])?;
    if kind.trim() != "tag" {
        return Ok(None);
    }
    Ok(Some(crate::git_output(
        root,
        &["for-each-ref", "--format=%(contents)", &reference],
    )?))
}

/// Returns the text of one file at a tag, or `None` when the commit has no
/// such file.
fn show_file(root: &Path, tag: &str, path: &str) -> Result<Option<String>> {
    if !crate::git_succeeds(root, &["cat-file", "-e", &format!("{tag}:{path}")])? {
        return Ok(None);
    }
    Ok(Some(crate::git_output(
        root,
        &["show", &format!("{tag}:{path}")],
    )?))
}

fn read_records(root: &Path) -> Result<BTreeMap<String, TagRecord>> {
    let path = root.join(RECORD_PATH);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("read {}", path.display()));
        }
    };
    let value: serde_json::Value =
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    let Some(entries) = value.as_object() else {
        bail!("{} is not a JSON object", path.display());
    };
    let mut records = BTreeMap::new();
    for (tag, entry) in entries {
        let object = entry.get("object").and_then(serde_json::Value::as_str);
        let commit = entry.get("commit").and_then(serde_json::Value::as_str);
        let (Some(object), Some(commit)) = (object, commit) else {
            bail!("{} has no object and commit for `{tag}`", path.display());
        };
        records.insert(
            tag.clone(),
            TagRecord {
                object: object.to_string(),
                commit: commit.to_string(),
            },
        );
    }
    Ok(records)
}

fn write_records(root: &Path, records: &BTreeMap<String, TagRecord>) -> Result<()> {
    let path = root.join(RECORD_PATH);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let mut entries = serde_json::Map::new();
    for (tag, record) in records {
        entries.insert(
            tag.clone(),
            serde_json::json!({ "object": record.object, "commit": record.commit }),
        );
    }
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(entries))
        .context("serialize tag records")?;
    fs::write(&path, format!("{text}\n")).with_context(|| format!("write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{TagRecord, message, moved, recorded_commit, tag_version};
    use semver::Version;

    fn record(object: &str, commit: &str) -> TagRecord {
        TagRecord {
            object: object.to_string(),
            commit: commit.to_string(),
        }
    }

    #[test]
    fn reads_release_versions() {
        assert_eq!(
            tag_version("v0.1.9"),
            Some(Version::parse("0.1.9").expect("test version"))
        );
        assert_eq!(tag_version("0.1.9"), None);
        assert_eq!(tag_version("v1.0"), None);
        assert_eq!(tag_version("release-1.0.0"), None);
    }

    #[test]
    fn reads_the_recorded_commit_from_a_message() {
        let text = "v0.1.10\n\ncommit 4c7b375e436ef26784137a31bbbf9dcccf845c42\n";
        assert_eq!(
            recorded_commit(text).as_deref(),
            Some("4c7b375e436ef26784137a31bbbf9dcccf845c42")
        );
        assert_eq!(recorded_commit("commit: abcdef12"), Some("abcdef12".into()));
        assert_eq!(recorded_commit("v0.1.9"), None);
        assert_eq!(recorded_commit("commit not-a-hash"), None);
        assert_eq!(recorded_commit("commit abc"), None);
    }

    #[test]
    fn the_tag_message_round_trips() {
        let version = Version::parse("0.1.10").expect("test version");
        let text = message(&version, "4c7b375e436ef26784137a31bbbf9dcccf845c42");
        assert!(text.starts_with("v0.1.10\n"));
        assert_eq!(
            recorded_commit(&text).as_deref(),
            Some("4c7b375e436ef26784137a31bbbf9dcccf845c42")
        );
    }

    #[test]
    fn accepts_an_unchanged_tag() {
        let tag = record("1111111", "2222222");
        assert_eq!(moved("v0.1.9", &tag, &tag.clone()), None);
    }

    #[test]
    fn rejects_a_recreated_tag() {
        let stored = record("1111111", "2222222");
        let current = record("3333333", "2222222");
        let problem = moved("v0.1.9", &stored, &current).expect("a new object is a move");
        assert!(problem.contains("moved"));
        assert!(problem.contains("1111111"));
    }

    #[test]
    fn rejects_a_tag_that_points_at_another_commit() {
        let stored = record("1111111", "2222222");
        let current = record("1111111", "3333333");
        let problem = moved("v0.1.9", &stored, &current).expect("a new commit is a move");
        assert!(problem.contains("moved"));
        assert!(problem.contains("3333333"));
    }
}
