//! Local debug and release builds with collected artifacts.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use semver::Version;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::version;

const CONFIG_WITHOUT_UPDATER: &str = r#"{"bundle":{"createUpdaterArtifacts":false}}"#;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Profile {
    Debug,
    Release,
}

impl Profile {
    fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }

    fn target(self) -> &'static str {
        self.name()
    }
}

struct Metadata {
    version: Version,
    commit: String,
    dirty: bool,
    rustc: String,
    updater_artifacts: bool,
}

struct Signing {
    key: String,
    password: String,
}

/// Builds the desktop application and writes `dist/<profile>`.
pub(crate) fn run(args: &[String]) -> Result<()> {
    let (profiles, updater_artifacts) = parse(args)?;
    if std::env::consts::ARCH != "x86_64" {
        bail!("the artifact names are defined for x86_64 builds");
    }
    let root = version::repo_root()?;
    let meta = Metadata {
        version: version::current(&root)?,
        commit: crate::git_output(&root, &["rev-parse", "HEAD"])?
            .trim()
            .to_string(),
        dirty: !crate::git_output(&root, &["status", "--porcelain"])?
            .trim()
            .is_empty(),
        rustc: rustc_version(&root)?,
        updater_artifacts,
    };
    for profile in profiles {
        build(&root, profile, &meta)?;
    }
    Ok(())
}

fn parse(args: &[String]) -> Result<(Vec<Profile>, bool)> {
    let mut profiles = None;
    let mut updater_artifacts = true;
    let mut iter = args.iter();
    while let Some(argument) = iter.next() {
        match argument.as_str() {
            "--profile" => {
                let value = iter.next().context("--profile needs a value")?;
                profiles = Some(match value.as_str() {
                    "debug" => vec![Profile::Debug],
                    "release" => vec![Profile::Release],
                    "all" => vec![Profile::Debug, Profile::Release],
                    other => bail!("`{other}` is not a build profile"),
                });
            }
            "--no-updater-artifacts" => updater_artifacts = false,
            other => bail!("unknown argument `{other}`"),
        }
    }
    let profiles = profiles.context("--profile is required (debug, release, or all)")?;
    Ok((profiles, updater_artifacts))
}

fn build(root: &Path, profile: Profile, meta: &Metadata) -> Result<()> {
    let dist = root.join("dist");
    let final_dir = dist.join(profile.name());
    let staging = dist.join(format!(".{}-staging", profile.name()));
    remove_tree(&final_dir)?;
    remove_tree(&staging)?;

    run_tauri(root, profile, meta.updater_artifacts)?;

    let exe_source = root.join("target").join(profile.target()).join("ghoul.exe");
    let installer_source = find_installer(root, profile, &meta.version)?;

    fs::create_dir_all(&staging).context("create the staging directory")?;
    let result = fill(&staging, profile, meta, &exe_source, &installer_source).and_then(|()| {
        fs::rename(&staging, &final_dir)
            .with_context(|| format!("move {} to {}", staging.display(), final_dir.display()))
    });
    if let Err(error) = result {
        if let Err(cleanup) = fs::remove_dir_all(&staging) {
            tracing::warn!(%cleanup, "could not clean the staging directory");
        }
        return Err(error);
    }

    let exe_name = artifact_name(meta, profile, false);
    let setup_name = artifact_name(meta, profile, true);
    for name in [exe_name, setup_name] {
        let path = final_dir.join(&name);
        report(&path)?;
    }
    tracing::info!(directory = %final_dir.display(), "build artifacts ready");
    Ok(())
}

fn run_tauri(root: &Path, profile: Profile, updater_artifacts: bool) -> Result<()> {
    let app = root.join("apps/desktop");
    let signing = if profile == Profile::Release && updater_artifacts {
        let signing = load_signing();
        if signing.is_none() {
            tracing::warn!(
                "updater artifacts are disabled because the signing key files are missing"
            );
        }
        signing
    } else {
        None
    };
    let disable_updater = profile == Profile::Debug || signing.is_none();
    if profile == Profile::Debug {
        tracing::info!("debug builds do not produce updater artifacts");
    } else if !updater_artifacts {
        tracing::info!("updater artifacts disabled by request");
    }

    let pnpm = if cfg!(windows) { "pnpm.cmd" } else { "pnpm" };
    let mut command = Command::new(pnpm);
    command.current_dir(&app).args(["tauri", "build"]);
    if disable_updater {
        command.arg("--config").arg(CONFIG_WITHOUT_UPDATER);
    }
    if profile == Profile::Debug {
        command.arg("--debug");
    }
    if let Some(signing) = &signing {
        command
            .env("TAURI_SIGNING_PRIVATE_KEY", &signing.key)
            .env("TAURI_SIGNING_PRIVATE_KEY_PASSWORD", &signing.password);
    }
    tracing::info!(profile = profile.name(), "running the Tauri build");
    let status = command.status().context("run pnpm tauri build")?;
    if !status.success() {
        bail!("tauri build failed for the {} profile", profile.name());
    }
    Ok(())
}

fn load_signing() -> Option<Signing> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let directory = PathBuf::from(local).join("Ghoul").join("updater");
    let key = fs::read_to_string(directory.join("ghoul.key")).ok()?;
    let password = fs::read_to_string(directory.join("password.txt")).ok()?;
    if key.trim().is_empty() || password.trim().is_empty() {
        return None;
    }
    Some(Signing {
        key,
        password: password.trim_end_matches(['\r', '\n']).to_string(),
    })
}

fn find_installer(root: &Path, profile: Profile, version: &Version) -> Result<PathBuf> {
    let directory = root
        .join("target")
        .join(profile.target())
        .join("bundle")
        .join("nsis");
    let mut found = Vec::new();
    for entry in fs::read_dir(&directory)
        .with_context(|| format!("read {}", directory.display()))?
        .flatten()
    {
        let path = entry.path();
        let matches = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| installer_matches(name, version));
        if matches {
            found.push(path);
        }
    }
    match found.len() {
        1 => found.pop().context("installer disappeared"),
        0 => bail!(
            "no NSIS installer for version {version} was created under {}",
            directory.display()
        ),
        _ => bail!(
            "more than one NSIS installer for version {version} was created under {}",
            directory.display()
        ),
    }
}

fn installer_matches(name: &str, version: &Version) -> bool {
    name.to_ascii_lowercase().ends_with("-setup.exe") && name.contains(&format!("_{version}_"))
}

fn fill(
    staging: &Path,
    profile: Profile,
    meta: &Metadata,
    exe_source: &Path,
    installer_source: &Path,
) -> Result<()> {
    let exe_name = artifact_name(meta, profile, false);
    let setup_name = artifact_name(meta, profile, true);
    let exe = staging.join(&exe_name);
    let setup = staging.join(&setup_name);
    fs::copy(exe_source, &exe).with_context(|| format!("copy {}", exe_source.display()))?;
    fs::copy(installer_source, &setup)
        .with_context(|| format!("copy {}", installer_source.display()))?;

    let exe_hash = sha256(&exe)?;
    let setup_hash = sha256(&setup)?;
    let sums = format!("{exe_hash}  {exe_name}\n{setup_hash}  {setup_name}\n");
    fs::write(staging.join("SHA256SUMS"), sums).context("write SHA256SUMS")?;

    let timestamp = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "could not format the build timestamp");
            "unknown".to_string()
        });
    let info = format!(
        "version: {}\ncommit: {}\ndirty: {}\nprofile: {}\nrustc: {}\ntimestamp: {timestamp}\n",
        meta.version,
        meta.commit,
        meta.dirty,
        profile.name(),
        meta.rustc
    );
    fs::write(staging.join("build-info.txt"), info).context("write build-info.txt")?;
    Ok(())
}

fn artifact_name(meta: &Metadata, profile: Profile, setup: bool) -> String {
    let base = format!("ghoul-{}-x64-{}", meta.version, profile.name());
    if setup {
        format!("{base}-setup.exe")
    } else {
        format!("{base}.exe")
    }
}

fn sha256(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = file
            .read(buffer.as_mut_slice())
            .with_context(|| format!("read {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn remove_tree(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("remove {}", path.display())),
    }
}

fn rustc_version(root: &Path) -> Result<String> {
    let output = Command::new("rustc")
        .arg("--version")
        .current_dir(root)
        .output()
        .context("run rustc --version")?;
    if !output.status.success() {
        bail!("rustc --version failed");
    }
    String::from_utf8(output.stdout)
        .context("rustc version is not UTF-8")
        .map(|text| text.trim().to_string())
}

fn report(path: &Path) -> Result<()> {
    let size = fs::metadata(path)
        .with_context(|| format!("stat {}", path.display()))?
        .len();
    let hash = sha256(path)?;
    tracing::info!(path = %path.display(), size, sha256 = %hash, "artifact");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Metadata, Profile, artifact_name, installer_matches, parse};
    use semver::Version;

    #[test]
    fn parses_profiles_and_the_updater_flag() {
        let (profiles, updater) =
            parse(&["--profile".to_string(), "all".to_string()]).expect("all profiles");
        assert_eq!(profiles, vec![Profile::Debug, Profile::Release]);
        assert!(updater);

        let (profiles, updater) = parse(&[
            "--no-updater-artifacts".to_string(),
            "--profile".to_string(),
            "release".to_string(),
        ])
        .expect("release without updater artifacts");
        assert_eq!(profiles, vec![Profile::Release]);
        assert!(!updater);
    }

    #[test]
    fn requires_a_profile() {
        assert!(parse(&[]).is_err());
        assert!(parse(&["--profile".to_string(), "fast".to_string()]).is_err());
    }

    #[test]
    fn selects_only_the_current_installer() {
        let version = Version::parse("0.1.5").expect("test version");
        assert!(installer_matches("Ghoul_0.1.5_x64-setup.exe", &version));
        assert!(!installer_matches("Ghoul_0.1.4_x64-setup.exe", &version));
        assert!(!installer_matches(
            "Ghoul_0.1.5_x64-setup.exe.sig",
            &version
        ));
    }

    #[test]
    fn names_the_artifacts_from_the_version_and_profile() {
        let meta = Metadata {
            version: Version::parse("0.1.4").expect("test version"),
            commit: String::new(),
            dirty: false,
            rustc: String::new(),
            updater_artifacts: true,
        };
        assert_eq!(
            artifact_name(&meta, Profile::Debug, false),
            "ghoul-0.1.4-x64-debug.exe"
        );
        assert_eq!(
            artifact_name(&meta, Profile::Release, true),
            "ghoul-0.1.4-x64-release-setup.exe"
        );
    }
}
