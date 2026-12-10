//! Installed client versions and the application log on disk.

use std::fs;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ghoul_core::types::VersionHash;
use serde::{Deserialize, Serialize};

use crate::types::{InstalledVersion, LogView};

const COMPLETE_MARKER: &str = ".ghoul-complete";
const INSTALL_RECORD: &str = ".ghoul-install.json";
const LOG_READ_BYTES: u64 = 256 * 1024;
const LOG_READ_LINES: usize = 2000;

/// The version directory that holds the current client.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CurrentInstall {
    /// The display version from the completion marker.
    pub(crate) version: String,
    /// The version hash.
    pub(crate) hash: String,
}

#[derive(Serialize, Deserialize)]
struct InstallRecord {
    channel: String,
    installed_at: u64,
}

/// Returns the newest complete client under a data root.
pub(crate) fn current_install(root: &Path) -> Option<CurrentInstall> {
    scan_versions(root)
        .into_iter()
        .next()
        .map(|entry| CurrentInstall {
            version: entry.version,
            hash: entry.hash,
        })
}

/// Lists every complete client under a data root, newest first.
pub(crate) fn scan_versions(root: &Path) -> Vec<InstalledVersion> {
    let versions = root.join("Versions");
    let Ok(entries) = fs::read_dir(&versions) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let Some(version) = read_version(&entry.path()) else {
            continue;
        };
        let hash = entry.file_name().to_string_lossy().into_owned();
        let record = read_record(&entry.path());
        let installed_at = record
            .as_ref()
            .map(|record| record.installed_at)
            .or_else(|| {
                entry
                    .metadata()
                    .ok()
                    .and_then(|metadata| metadata.modified().ok())
                    .and_then(system_time_millis)
            });
        let bytes = directory_size(&entry.path());
        found.push(InstalledVersion {
            version,
            hash,
            channel: record.map(|record| record.channel),
            bytes,
            installed_at,
            current: false,
        });
    }
    found.sort_by(|left, right| {
        right
            .installed_at
            .unwrap_or_default()
            .cmp(&left.installed_at.unwrap_or_default())
            .then_with(|| right.version.cmp(&left.version))
    });
    if let Some(first) = found.first_mut() {
        first.current = true;
    }
    found
}

fn read_version(directory: &Path) -> Option<String> {
    let marker = directory.join(COMPLETE_MARKER);
    let text = fs::read_to_string(marker).ok()?;
    let version = text.trim();
    if version.is_empty() || !directory.join("RobloxPlayerBeta.exe").is_file() {
        return None;
    }
    Some(version.to_string())
}

fn read_record(directory: &Path) -> Option<InstallRecord> {
    let bytes = fs::read(directory.join(INSTALL_RECORD)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn directory_size(directory: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(directory) else {
        return 0;
    };
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            total = total.saturating_add(directory_size(&entry.path()));
        } else if let Ok(metadata) = entry.metadata() {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

/// Records the channel and install time beside a completed version.
pub(crate) fn write_install_record(directory: &Path, channel: &str) {
    let record = InstallRecord {
        channel: channel.to_string(),
        installed_at: now_millis(),
    };
    let Ok(bytes) = serde_json::to_vec(&record) else {
        return;
    };
    let path = directory.join(INSTALL_RECORD);
    let temporary = directory.join(format!("{INSTALL_RECORD}.tmp"));
    if let Err(error) = fs::write(&temporary, bytes).and_then(|()| fs::rename(&temporary, &path)) {
        tracing::debug!(%error, path = %path.display(), "could not write the install record");
    }
}

/// Removes one installed version.
///
/// # Errors
///
/// Returns a message when the hash is invalid or the directory cannot be
/// removed, for example because the client is running.
pub(crate) fn remove_version(root: &Path, hash: &str) -> Result<(), String> {
    let version = VersionHash::new(hash).map_err(|_| "That version is not valid.".to_string())?;
    let path = root.join("Versions").join(version.as_str());
    if !path.is_dir() {
        return Err("That version is not installed.".to_string());
    }
    fs::remove_dir_all(&path).map_err(|error| {
        tracing::warn!(%error, path = %path.display(), "could not remove a version");
        "The version could not be removed. Close Roblox and try again.".to_string()
    })
}

/// Removes every installed version except the newest.
///
/// # Errors
///
/// Returns a message when a directory cannot be removed.
pub(crate) fn remove_old_versions(root: &Path) -> Result<usize, String> {
    let versions = scan_versions(root);
    let mut removed = 0;
    for version in versions.into_iter().skip(1) {
        remove_version(root, &version.hash)?;
        removed += 1;
    }
    Ok(removed)
}

/// Reads the end of the current application log.
pub(crate) fn read_current_log(logs_dir: &Path) -> LogView {
    let path = newest_log(logs_dir);
    let Some(path) = path else {
        return LogView {
            path: String::new(),
            lines: Vec::new(),
            truncated: false,
        };
    };
    match read_tail(&path) {
        Ok((lines, truncated)) => LogView {
            path: path.display().to_string(),
            lines,
            truncated,
        },
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "could not read the application log");
            LogView {
                path: path.display().to_string(),
                lines: Vec::new(),
                truncated: false,
            }
        }
    }
}

fn newest_log(directory: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(directory).ok()?;
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("ghoul.log") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
        if newest
            .as_ref()
            .is_none_or(|(newest_time, _)| modified > *newest_time)
        {
            newest = Some((modified, entry.path()));
        }
    }
    newest.map(|(_, path)| path)
}

fn open_shared(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        const FILE_SHARE_READ: u32 = 0x1;
        const FILE_SHARE_WRITE: u32 = 0x2;
        const FILE_SHARE_DELETE: u32 = 0x4;
        // The logger keeps the file open for append. Reading must never wait
        // for it or block the install worker.
        options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
    }
    options.open(path)
}

fn read_tail(path: &Path) -> std::io::Result<(Vec<String>, bool)> {
    let mut file = open_shared(path)?;
    let length = file.metadata()?.len();
    let mut truncated = length > LOG_READ_BYTES;
    let start = length.saturating_sub(LOG_READ_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::with_capacity(usize::try_from(length - start).unwrap_or(0));
    file.read_to_end(&mut bytes)?;
    if start > 0
        && let Some(newline) = bytes.iter().position(|byte| *byte == b'\n')
    {
        bytes.drain(..=newline);
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();
    if lines.len() > LOG_READ_LINES {
        truncated = true;
        lines.drain(..lines.len() - LOG_READ_LINES);
    }
    Ok((lines, truncated))
}

/// Returns the current time in milliseconds since the Unix epoch.
pub(crate) fn now_millis() -> u64 {
    system_time_millis(SystemTime::now()).unwrap_or_default()
}

fn system_time_millis(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs;

    use super::{
        current_install, read_current_log, remove_old_versions, remove_version, scan_versions,
        write_install_record,
    };
    use std::io::Write as _;
    use std::sync::mpsc;
    use std::time::Duration;

    fn install(root: &std::path::Path, hash: &str, version: &str) {
        let directory = root.join("Versions").join(hash);
        fs::create_dir_all(&directory).expect("version directory");
        fs::write(directory.join(".ghoul-complete"), format!("{version}\n")).expect("marker");
        fs::write(directory.join("RobloxPlayerBeta.exe"), b"client").expect("client");
        fs::write(directory.join("content.bin"), vec![0_u8; 128]).expect("content");
    }

    #[test]
    fn scans_and_marks_the_newest_version() {
        let temp = tempfile::tempdir().expect("temp dir");
        install(temp.path(), "version-aaaaaaaaaaaaaaaa", "0.1.0.1");
        std::thread::sleep(std::time::Duration::from_millis(20));
        install(temp.path(), "version-bbbbbbbbbbbbbbbb", "0.2.0.2");
        write_install_record(
            &temp.path().join("Versions/version-bbbbbbbbbbbbbbbb"),
            "zcanary",
        );

        let versions = scan_versions(temp.path());
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].version, "0.2.0.2");
        assert_eq!(versions[0].channel.as_deref(), Some("zcanary"));
        assert!(versions[0].current);
        assert!(versions[0].bytes >= 134);
        assert!(!versions[1].current);
        assert_eq!(
            current_install(temp.path()).expect("current").hash,
            "version-bbbbbbbbbbbbbbbb"
        );
    }

    #[test]
    fn removes_one_or_all_old_versions() {
        let temp = tempfile::tempdir().expect("temp dir");
        install(temp.path(), "version-aaaaaaaaaaaaaaaa", "0.1.0.1");
        std::thread::sleep(std::time::Duration::from_millis(20));
        install(temp.path(), "version-bbbbbbbbbbbbbbbb", "0.2.0.2");
        assert_eq!(remove_old_versions(temp.path()).expect("remove old"), 1);
        assert_eq!(scan_versions(temp.path()).len(), 1);
        assert!(remove_version(temp.path(), "version-bbbbbbbbbbbbbbbb").is_ok());
        assert!(scan_versions(temp.path()).is_empty());
        assert!(remove_version(temp.path(), "../escape").is_err());
    }

    #[test]
    fn reads_only_the_log_tail() {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut content = String::new();
        for index in 0..3000 {
            writeln!(content, "line {index}").expect("write");
        }
        fs::write(temp.path().join("ghoul.log.2026-12-10"), content).expect("log");
        let view = read_current_log(temp.path());
        assert_eq!(view.lines.len(), 2000);
        assert!(view.truncated);
        assert_eq!(view.lines.last().map(String::as_str), Some("line 2999"));
    }

    #[test]
    fn a_missing_log_is_empty() {
        let temp = tempfile::tempdir().expect("temp dir");
        let view = read_current_log(temp.path());
        assert!(view.lines.is_empty());
        assert!(view.path.is_empty());
    }

    #[test]
    fn reads_while_a_writer_holds_the_log_open() {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("ghoul.log.2026-12-10");
        let mut writer = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("log writer");
        writeln!(writer, "install: package download started").expect("write");
        writer.flush().expect("flush");

        let directory = temp.path().to_path_buf();
        let (sender, receiver) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            sender
                .send(read_current_log(&directory))
                .expect("send log view");
        });
        let view = receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("log read returns while the install worker holds the file");
        reader.join().expect("reader thread");
        assert!(
            view.lines
                .iter()
                .any(|line| line.contains("package download started"))
        );

        writeln!(writer, "install: complete").expect("write");
        writer.flush().expect("flush");
        let view = read_current_log(temp.path());
        assert!(
            view.lines
                .iter()
                .any(|line| line.contains("install: complete"))
        );
    }
}
