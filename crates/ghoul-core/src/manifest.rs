//! Parser for the client package manifest.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::types::{Md5Error, Md5Hash, PackageName, PackageNameError};

/// The only package manifest format this crate reads.
pub const SUPPORTED_FORMAT: u32 = 0;

const MAX_PACKAGES: usize = 4096;

/// One downloadable client package.
///
/// # Examples
///
/// ```
/// use ghoul_core::manifest::Package;
/// use ghoul_core::types::{Md5Hash, PackageName};
///
/// let package = Package::new(
///     PackageName::new("content-sky.zip").expect("name"),
///     Md5Hash::from_hex("1d0390337d1a4a58e5514be1a9481ad6").expect("digest"),
///     2448711,
///     4304365,
/// );
/// assert_eq!(package.name().as_str(), "content-sky.zip");
/// ```
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Package {
    name: PackageName,
    md5: Md5Hash,
    compressed_size: u64,
    uncompressed_size: u64,
}

impl Package {
    /// Builds a package entry.
    pub fn new(
        name: PackageName,
        md5: Md5Hash,
        compressed_size: u64,
        uncompressed_size: u64,
    ) -> Self {
        Self {
            name,
            md5,
            compressed_size,
            uncompressed_size,
        }
    }

    /// Returns the package file name.
    pub fn name(&self) -> &PackageName {
        &self.name
    }

    /// Returns the expected MD5 digest of the downloaded file.
    pub fn md5(&self) -> Md5Hash {
        self.md5
    }

    /// Returns the download size in bytes.
    pub fn compressed_size(&self) -> u64 {
        self.compressed_size
    }

    /// Returns the size after extraction in bytes.
    pub fn uncompressed_size(&self) -> u64 {
        self.uncompressed_size
    }
}

/// A parsed package manifest.
///
/// # Examples
///
/// ```
/// use ghoul_core::manifest::parse_manifest;
///
/// let text = "v0\ncontent-sky.zip\n1d0390337d1a4a58e5514be1a9481ad6\n2448711\n4304365\n";
/// let manifest = parse_manifest(text).expect("valid manifest");
/// assert_eq!(manifest.packages().len(), 1);
/// assert_eq!(manifest.total_compressed_size(), 2448711);
/// ```
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PackageManifest {
    format: u32,
    packages: Vec<Package>,
}

impl PackageManifest {
    /// Builds a manifest from parts.
    #[must_use]
    pub fn new(format: u32, packages: Vec<Package>) -> Self {
        Self { format, packages }
    }

    /// Returns the manifest format version.
    pub fn format(&self) -> u32 {
        self.format
    }

    /// Returns the packages in manifest order.
    pub fn packages(&self) -> &[Package] {
        &self.packages
    }

    /// Returns the sum of all compressed package sizes.
    pub fn total_compressed_size(&self) -> u64 {
        self.packages
            .iter()
            .map(Package::compressed_size)
            .fold(0, u64::saturating_add)
    }
}

/// Parses a package manifest.
///
/// The format starts with `v0`, followed by blocks of four lines: package
/// name, MD5 digest, compressed size and uncompressed size. Empty lines are
/// ignored.
///
/// # Errors
///
/// Returns [`ManifestError`] if the header is not `v0`, a block is incomplete,
/// a value is invalid, or a package name repeats.
///
/// # Examples
///
/// ```
/// use ghoul_core::manifest::parse_manifest;
///
/// assert!(parse_manifest("").is_err());
/// assert!(parse_manifest("v1\n").is_err());
/// ```
pub fn parse_manifest(text: &str) -> Result<PackageManifest, ManifestError> {
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim_end_matches('\r')))
        .filter(|(_, line)| !line.trim().is_empty());

    let Some((header_line, header)) = lines.next() else {
        return Err(ManifestError::Empty);
    };
    let format = header
        .strip_prefix('v')
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|format| *format == SUPPORTED_FORMAT)
        .ok_or(ManifestError::UnsupportedFormat {
            line: header_line,
            header: header.to_string(),
        })?;

    let entries: Vec<(usize, &str)> = lines.collect();
    if !entries.len().is_multiple_of(4) {
        let line = entries
            .get(entries.len() - entries.len() % 4)
            .map_or(header_line + 1, |(line, _)| *line);
        return Err(ManifestError::Truncated { line });
    }
    if entries.is_empty() {
        return Err(ManifestError::NoPackages);
    }
    if entries.len() / 4 > MAX_PACKAGES {
        return Err(ManifestError::TooManyPackages);
    }

    let mut packages = Vec::with_capacity(entries.len() / 4);
    let mut seen = HashSet::new();
    for block in entries.chunks_exact(4) {
        let Some((line, name)) = block.first() else {
            continue;
        };
        let mut block = block.iter().skip(1);
        let Some((_, digest)) = block.next() else {
            continue;
        };
        let Some((_, compressed)) = block.next() else {
            continue;
        };
        let Some((_, uncompressed)) = block.next() else {
            continue;
        };

        let name = PackageName::new(*name).map_err(|source| ManifestError::Package {
            line: *line,
            source,
        })?;
        if !seen.insert(name.clone()) {
            return Err(ManifestError::Duplicate {
                name: name.as_str().to_string(),
            });
        }
        let md5 = Md5Hash::from_hex(digest).map_err(|source| ManifestError::Digest {
            line: *line + 1,
            source,
        })?;
        let compressed_size = parse_size(compressed, *line + 2)?;
        let uncompressed_size = parse_size(uncompressed, *line + 3)?;
        packages.push(Package::new(name, md5, compressed_size, uncompressed_size));
    }

    Ok(PackageManifest { format, packages })
}

fn parse_size(text: &str, line: usize) -> Result<u64, ManifestError> {
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
        return Err(ManifestError::Size {
            line,
            value: text.to_string(),
        });
    }
    text.parse::<u64>().map_err(|_| ManifestError::Size {
        line,
        value: text.to_string(),
    })
}

/// Error returned when a package manifest is invalid.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ManifestError {
    /// The manifest has no header.
    #[error("package manifest is empty")]
    Empty,
    /// The header is not the supported format.
    #[error("package manifest line {line} has unsupported header `{header}`")]
    UnsupportedFormat {
        /// One-based line number.
        line: usize,
        /// The header text.
        header: String,
    },
    /// The manifest ends in the middle of a package block.
    #[error("package manifest ends in the middle of an entry at line {line}")]
    Truncated {
        /// One-based line number.
        line: usize,
    },
    /// A package name is invalid.
    #[error("package manifest line {line} has an invalid package name: {source}")]
    Package {
        /// One-based line number.
        line: usize,
        /// The name error.
        #[source]
        source: PackageNameError,
    },
    /// A digest is invalid.
    #[error("package manifest line {line} has an invalid digest: {source}")]
    Digest {
        /// One-based line number.
        line: usize,
        /// The digest error.
        #[source]
        source: Md5Error,
    },
    /// A size is invalid.
    #[error("package manifest line {line} has an invalid size `{value}`")]
    Size {
        /// One-based line number.
        line: usize,
        /// The rejected value.
        value: String,
    },
    /// A package name repeats.
    #[error("package `{name}` appears more than once")]
    Duplicate {
        /// The repeated name.
        name: String,
    },
    /// The manifest has no packages.
    #[error("package manifest has no packages")]
    NoPackages,
    /// The manifest has more packages than this crate accepts.
    #[error("package manifest has too many packages")]
    TooManyPackages,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use proptest::prelude::*;

    use super::{ManifestError, Package, parse_manifest};
    use crate::types::{Md5Hash, PackageName};

    #[test]
    fn parses_the_live_format() {
        let text = "v0\nRobloxApp.zip\n2244677170700e59cd4807371a2fb96b\n142897635\n180424235\ncontent-sky.zip\n1d0390337d1a4a58e5514be1a9481ad6\n2448711\n4304365\n";
        let manifest = parse_manifest(text).expect("manifest parses");
        assert_eq!(manifest.format(), 0);
        assert_eq!(manifest.packages().len(), 2);
        assert_eq!(manifest.packages()[0].name().as_str(), "RobloxApp.zip");
        assert_eq!(manifest.packages()[1].compressed_size(), 2_448_711);
        assert_eq!(manifest.total_compressed_size(), 145_346_346);
    }

    #[test]
    fn accepts_crlf_and_blank_lines() {
        let text = "v0\r\n\r\ncontent-sky.zip\r\n1d0390337d1a4a58e5514be1a9481ad6\r\n2448711\r\n4304365\r\n\r\n";
        assert_eq!(
            parse_manifest(text)
                .expect("manifest parses")
                .packages()
                .len(),
            1
        );
    }

    #[test]
    fn rejects_incomplete_blocks() {
        let text = "v0\ncontent-sky.zip\n1d0390337d1a4a58e5514be1a9481ad6\n1\n";
        assert!(matches!(
            parse_manifest(text),
            Err(ManifestError::Truncated { .. })
        ));
    }

    #[test]
    fn rejects_bad_headers() {
        assert!(matches!(parse_manifest(""), Err(ManifestError::Empty)));
        assert!(matches!(
            parse_manifest("v1\n"),
            Err(ManifestError::UnsupportedFormat { .. })
        ));
        assert!(matches!(
            parse_manifest("pkg\n"),
            Err(ManifestError::UnsupportedFormat { .. })
        ));
    }

    #[test]
    fn rejects_duplicates() {
        let block = "content-sky.zip\n1d0390337d1a4a58e5514be1a9481ad6\n1\n2\n";
        let text = format!("v0\n{block}{block}");
        assert!(matches!(
            parse_manifest(&text),
            Err(ManifestError::Duplicate { .. })
        ));
    }

    #[test]
    fn rejects_bad_sizes() {
        let text = "v0\ncontent-sky.zip\n1d0390337d1a4a58e5514be1a9481ad6\n-1\n2\n";
        assert!(matches!(
            parse_manifest(text),
            Err(ManifestError::Size { .. })
        ));
    }

    fn package_strategy() -> impl Strategy<Value = Package> {
        (
            "[A-Za-z0-9_.-]{1,24}"
                .prop_filter("safe component", |name| name != "." && name != ".."),
            "[0-9a-f]{32}",
            0_u64..10_000_000,
            0_u64..10_000_000,
        )
            .prop_map(|(name, digest, compressed, uncompressed)| {
                Package::new(
                    PackageName::new(name).expect("generated name"),
                    Md5Hash::from_hex(&digest).expect("generated digest"),
                    compressed,
                    uncompressed,
                )
            })
    }

    proptest! {
        #[test]
        fn any_text_does_not_panic(text in "\\PC{0,2000}") {
            let _ = parse_manifest(&text);
        }

        #[test]
        fn valid_manifests_round_trip(
            packages in proptest::collection::vec(package_strategy(), 1..8).prop_filter(
                "unique package names",
                |packages| {
                    let mut seen = HashSet::new();
                    packages
                        .iter()
                        .all(|package| seen.insert(package.name().as_str()))
                },
            ),
        ) {
            let mut text = String::from("v0\n");
            for package in &packages {
                text.push_str(package.name().as_str());
                text.push('\n');
                text.push_str(&package.md5().to_hex());
                text.push('\n');
                text.push_str(&package.compressed_size().to_string());
                text.push('\n');
                text.push_str(&package.uncompressed_size().to_string());
                text.push('\n');
            }
            let parsed = parse_manifest(&text).expect("generated manifest parses");
            prop_assert_eq!(parsed.packages(), packages.as_slice());
        }
    }
}
