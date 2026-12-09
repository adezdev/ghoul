//! Safe archive extraction.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use ghoul_core::types::PackageName;

pub(crate) fn extract_zip(
    zip_path: &Path,
    destination: &Path,
    package: &PackageName,
) -> Result<(), ExtractError> {
    let file = File::open(zip_path).map_err(|source| io_error(package, source))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|source| ExtractError::Zip {
        package: package.clone(),
        source,
    })?;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|source| ExtractError::Zip {
                package: package.clone(),
                source,
            })?;

        let entry_name = entry
            .name()
            .map_err(|source| ExtractError::Zip {
                package: package.clone(),
                source,
            })?
            .into_owned();
        let is_dir = entry.is_dir() || entry_name.ends_with('/') || entry_name.ends_with('\\');
        let Some(relative) = safe_path(&entry_name, is_dir) else {
            return Err(ExtractError::UnsafeEntry {
                package: package.clone(),
                entry: entry_name,
            });
        };
        if relative.as_os_str().is_empty() {
            continue;
        }
        if entry.unix_mode().is_some_and(is_symlink) {
            return Err(ExtractError::Symlink {
                package: package.clone(),
            });
        }

        let output = destination.join(&relative);
        if is_dir {
            fs::create_dir_all(&output).map_err(|source| io_error(package, source))?;
            continue;
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|source| io_error(package, source))?;
        }
        let mut target = File::create(&output).map_err(|source| io_error(package, source))?;
        io::copy(&mut entry, &mut target).map_err(|source| io_error(package, source))?;
    }
    Ok(())
}

/// Turns an archive entry name into a relative path that cannot escape the
/// destination.
///
/// Roblox config archives use backslashes and can start directory entries
/// with a separator. The leading separator is dropped for directories only.
fn safe_path(name: &str, is_dir: bool) -> Option<PathBuf> {
    let normalized = name.replace('\\', "/");
    let candidate = if is_dir {
        normalized.trim_matches('/')
    } else {
        normalized.as_str()
    };
    if candidate.is_empty() {
        return if is_dir { Some(PathBuf::new()) } else { None };
    }

    let mut relative = PathBuf::new();
    for segment in candidate.split('/') {
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.ends_with('.')
            || segment.ends_with(' ')
            || segment.contains(':')
            || segment.chars().any(char::is_control)
            || is_reserved_device(segment)
        {
            return None;
        }
        relative.push(segment);
    }
    Some(relative)
}

fn is_reserved_device(segment: &str) -> bool {
    let stem = segment
        .split_once('.')
        .map_or(segment, |(stem, _)| stem)
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|digit| {
                matches!(digit, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
            })
        })
}

fn is_symlink(mode: u32) -> bool {
    mode & 0o170_000 == 0o120_000
}

fn io_error(package: &PackageName, source: io::Error) -> ExtractError {
    ExtractError::Io {
        package: package.clone(),
        source,
    }
}

/// Error returned when a package cannot be extracted.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExtractError {
    /// The package is not a zip archive.
    #[error("package {package} is not a valid zip archive: {source}")]
    Zip {
        /// The package being extracted.
        package: PackageName,
        /// The archive error.
        #[source]
        source: zip::result::ZipError,
    },
    /// An entry would escape the destination directory.
    #[error("package {package} has an unsafe entry `{entry}`")]
    UnsafeEntry {
        /// The package being extracted.
        package: PackageName,
        /// The rejected entry name.
        entry: String,
    },
    /// The package contains a symbolic link.
    #[error("package {package} contains a symbolic link")]
    Symlink {
        /// The package being extracted.
        package: PackageName,
    },
    /// A filesystem operation failed.
    #[error("could not extract package {package}: {source}")]
    Io {
        /// The package being extracted.
        package: PackageName,
        /// The filesystem error.
        #[source]
        source: io::Error,
    },
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::{ExtractError, extract_zip};
    use ghoul_core::types::PackageName;

    fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buffer = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buffer));
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (name, content) in entries {
                writer.start_file(*name, options).expect("entry starts");
                writer.write_all(content).expect("entry writes");
            }
            writer.finish().expect("zip finishes");
        }
        buffer
    }

    #[test]
    fn extracts_nested_files() {
        let temp = tempfile::tempdir().expect("temp dir");
        let zip_path = temp.path().join("pkg.zip");
        std::fs::write(&zip_path, zip_with(&[("content/sky.txt", b"sky")])).expect("zip written");
        let destination = temp.path().join("out");
        let package = PackageName::new("content-sky.zip").expect("package name");
        extract_zip(&zip_path, &destination, &package).expect("extracts");
        assert_eq!(
            std::fs::read_to_string(destination.join("content/sky.txt")).expect("file"),
            "sky"
        );
    }

    #[test]
    fn extracts_backslash_names_from_roblox_configs() {
        let temp = tempfile::tempdir().expect("temp dir");
        let zip_path = temp.path().join("pkg.zip");
        let archive = zip_with(&[
            ("\\", b""),
            ("\\Config\\", b""),
            ("Config\\app.json", b"{}"),
        ]);
        std::fs::write(&zip_path, archive).expect("zip written");
        let destination = temp.path().join("out");
        let package = PackageName::new("content-configs.zip").expect("package name");
        extract_zip(&zip_path, &destination, &package).expect("extracts");
        assert_eq!(
            std::fs::read_to_string(destination.join("Config").join("app.json")).expect("file"),
            "{}"
        );
    }

    #[test]
    fn rejects_parent_traversal() {
        let temp = tempfile::tempdir().expect("temp dir");
        let zip_path = temp.path().join("pkg.zip");
        std::fs::write(&zip_path, zip_with(&[("../escape.txt", b"bad")])).expect("zip written");
        let destination = temp.path().join("out");
        std::fs::create_dir_all(&destination).expect("destination");
        let package = PackageName::new("pkg.zip").expect("package name");
        let error = extract_zip(&zip_path, &destination, &package).expect_err("rejects entry");
        assert!(matches!(error, ExtractError::UnsafeEntry { .. }));
        assert!(!temp.path().join("escape.txt").exists());
    }

    #[test]
    fn rejects_absolute_paths() {
        let temp = tempfile::tempdir().expect("temp dir");
        let zip_path = temp.path().join("pkg.zip");
        std::fs::write(&zip_path, zip_with(&[("/absolute.txt", b"bad")])).expect("zip written");
        let destination = temp.path().join("out");
        std::fs::create_dir_all(&destination).expect("destination");
        let package = PackageName::new("pkg.zip").expect("package name");
        let error = extract_zip(&zip_path, &destination, &package).expect_err("rejects entry");
        assert!(matches!(error, ExtractError::UnsafeEntry { .. }));
    }

    #[test]
    fn rejects_drive_paths() {
        let temp = tempfile::tempdir().expect("temp dir");
        let zip_path = temp.path().join("pkg.zip");
        std::fs::write(&zip_path, zip_with(&[("C:\\evil.txt", b"bad")])).expect("zip written");
        let destination = temp.path().join("out");
        std::fs::create_dir_all(&destination).expect("destination");
        let package = PackageName::new("pkg.zip").expect("package name");
        let error = extract_zip(&zip_path, &destination, &package).expect_err("rejects entry");
        assert!(matches!(error, ExtractError::UnsafeEntry { .. }));
    }
}
