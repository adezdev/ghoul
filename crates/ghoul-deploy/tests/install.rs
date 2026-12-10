//! The install pipeline driven by a fake deployment source.

use std::collections::HashMap;
use std::io::Write as _;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ghoul_core::manifest::{Package, PackageManifest};
use ghoul_core::types::{Channel, Md5Hash, PackageName, VersionHash};
use ghoul_deploy::install::{
    InstallError, InstallOptions, InstallProgress, InstallStage, Installation, Installer, Layout,
    ProgressSink,
};
use ghoul_deploy::source::{ClientVersion, DeploymentSource, SourceError};
use tokio::io::AsyncWrite;

const VERSION: &str = "version-0123456789abcdef";

struct Fake {
    client: ClientVersion,
    manifest: PackageManifest,
    files: HashMap<String, Vec<u8>>,
    fail_first: usize,
    corrupt: bool,
    downloads: Arc<AtomicUsize>,
}

impl DeploymentSource for Fake {
    async fn client_version(&self, _channel: &Channel) -> Result<ClientVersion, SourceError> {
        Ok(self.client.clone())
    }

    async fn package_manifest(
        &self,
        _version: &VersionHash,
    ) -> Result<PackageManifest, SourceError> {
        Ok(self.manifest.clone())
    }

    async fn download(
        &self,
        _version: &VersionHash,
        package: &PackageName,
        sink: &mut (dyn AsyncWrite + Unpin + Send),
    ) -> Result<(), SourceError> {
        let attempt = self.downloads.fetch_add(1, Ordering::SeqCst);
        if attempt < self.fail_first {
            return Err(SourceError::NoEndpoints);
        }
        let mut payload = self
            .files
            .get(package.as_str())
            .cloned()
            .unwrap_or_default();
        if self.corrupt
            && let Some(first) = payload.first_mut()
        {
            *first ^= 0xff;
        }
        let mut written = 0;
        while written < payload.len() {
            let chunk = payload.get(written..).unwrap_or_default();
            let count =
                std::future::poll_fn(|cx| Pin::new(&mut *sink).poll_write(cx, chunk)).await?;
            if count == 0 {
                break;
            }
            written += count;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Recorder {
    stages: Mutex<Vec<InstallStage>>,
}

impl ProgressSink for Recorder {
    fn update(&self, progress: &InstallProgress) {
        if let Ok(mut stages) = self.stages.lock() {
            stages.push(progress.stage());
        }
    }
}

fn zip_with(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buffer));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, content) in entries {
            writer.start_file(*name, options).expect("entry starts");
            writer.write_all(content.as_bytes()).expect("entry writes");
        }
        writer.finish().expect("zip finishes");
    }
    buffer
}

fn md5_hex(bytes: &[u8]) -> String {
    format!("{:x}", md5::compute(bytes))
}

fn fake(entries: &[(&str, &str)]) -> Fake {
    let mut files = HashMap::new();
    let mut packages = Vec::new();
    for (index, (name, content)) in entries.iter().enumerate() {
        let archive = if name.to_ascii_lowercase().ends_with(".zip") {
            zip_with(&[(&format!("content/{index}.txt"), content)])
        } else {
            content.as_bytes().to_vec()
        };
        let package_name = PackageName::new(*name).expect("package name");
        let digest = Md5Hash::from_hex(&md5_hex(&archive)).expect("digest");
        packages.push(Package::new(
            package_name.clone(),
            digest,
            u64::try_from(archive.len()).expect("size"),
            u64::try_from(archive.len()).expect("size"),
        ));
        files.insert(package_name.as_str().to_string(), archive);
    }
    let upload = VersionHash::new(VERSION).expect("version hash");
    Fake {
        client: ClientVersion::new("0.1.0.1", upload, None),
        manifest: PackageManifest::new(0, packages),
        files,
        fail_first: 0,
        corrupt: false,
        downloads: Arc::new(AtomicUsize::new(0)),
    }
}

fn package(name: &str) -> PackageName {
    PackageName::new(name).expect("package name")
}

#[tokio::test]
async fn installs_packages_and_writes_the_marker() {
    let fake = fake(&[
        ("content-sky.zip", "sky"),
        ("RobloxApp.zip", "app"),
        ("RobloxPlayerInstaller.exe", "installer"),
    ]);
    let temp = tempfile::tempdir().expect("temp dir");
    let layout = Layout::new(temp.path().join("Ghoul"));
    let installer = Installer::new(fake, layout.clone());
    let recorder = Recorder::default();

    let installation: Installation = installer
        .install(&Channel::live(), &recorder)
        .await
        .expect("install succeeds");

    assert!(!installation.reused());
    assert!(installation.path().join(".ghoul-complete").is_file());
    assert!(installation.path().join("content/0.txt").is_file());
    assert!(installation.path().join("content/1.txt").is_file());
    assert_eq!(
        std::fs::read_to_string(installation.path().join("RobloxPlayerInstaller.exe"))
            .expect("installer file"),
        "installer"
    );
    assert!(
        installer
            .is_installed(installation.client().upload())
            .await
            .expect("check")
    );
    let stages = recorder.stages.lock().expect("stages");
    assert_eq!(stages.first(), Some(&InstallStage::Resolving));
    assert_eq!(stages.last(), Some(&InstallStage::Done));
}

#[tokio::test]
async fn reuses_a_complete_version() {
    let temp = tempfile::tempdir().expect("temp dir");
    let fake = fake(&[("content-sky.zip", "sky")]);
    let downloads = Arc::clone(&fake.downloads);
    let installer = Installer::new(fake, Layout::new(temp.path().join("Ghoul")));
    let first = installer
        .install(&Channel::live(), &ghoul_deploy::NoProgress)
        .await
        .expect("first install");
    let second = installer
        .install(&Channel::live(), &ghoul_deploy::NoProgress)
        .await
        .expect("second install");
    assert!(second.reused());
    assert_eq!(second.path(), first.path());
    assert_eq!(downloads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn removes_old_versions() {
    let temp = tempfile::tempdir().expect("temp dir");
    let layout = Layout::new(temp.path().join("Ghoul"));
    let old = layout.versions_dir().join("version-ffffffffffffffff");
    std::fs::create_dir_all(&old).expect("old version");
    std::fs::write(old.join("RobloxPlayerBeta.exe"), b"old").expect("old file");

    let fake = fake(&[("content-sky.zip", "sky")]);
    let installer = Installer::new(fake, layout);
    let installation = installer
        .install(&Channel::live(), &ghoul_deploy::NoProgress)
        .await
        .expect("install succeeds");
    assert!(!old.exists());
    assert!(installation.path().is_dir());
}

#[tokio::test]
async fn retries_a_failed_package() {
    let mut fake = fake(&[("content-sky.zip", "sky")]);
    fake.fail_first = 1;
    let temp = tempfile::tempdir().expect("temp dir");
    let installer = Installer::with_options(
        fake,
        Layout::new(temp.path().join("Ghoul")),
        InstallOptions {
            retries: 2,
            retry_delay: std::time::Duration::from_millis(1),
            ..InstallOptions::default()
        },
    );
    let installation = installer
        .install(&Channel::live(), &ghoul_deploy::NoProgress)
        .await
        .expect("retry succeeds");
    assert!(installation.path().join(".ghoul-complete").is_file());
}

#[tokio::test]
async fn rejects_a_corrupt_package() {
    let mut fake = fake(&[("content-sky.zip", "sky")]);
    fake.corrupt = true;
    let temp = tempfile::tempdir().expect("temp dir");
    let layout = Layout::new(temp.path().join("Ghoul"));
    let installer = Installer::with_options(
        fake,
        layout.clone(),
        InstallOptions {
            retries: 1,
            retry_delay: std::time::Duration::from_millis(1),
            ..InstallOptions::default()
        },
    );
    let error = installer
        .install(&Channel::live(), &ghoul_deploy::NoProgress)
        .await
        .expect_err("corrupt package fails");
    match error {
        InstallError::Download {
            attempts, source, ..
        } => {
            assert_eq!(attempts, 2);
            assert!(matches!(
                source.downcast_ref::<InstallError>(),
                Some(InstallError::HashMismatch { .. })
            ));
        }
        other => panic!("unexpected error: {other}"),
    }
    let version = VersionHash::new(VERSION).expect("hash");
    assert!(!layout.version_dir(&version).exists());
}

#[tokio::test]
async fn stops_before_install_when_cancelled() {
    let fake = fake(&[("content-sky.zip", "sky")]);
    let temp = tempfile::tempdir().expect("temp dir");
    let layout = Layout::new(temp.path().join("Ghoul"));
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let installer = Installer::with_options(
        fake,
        layout.clone(),
        InstallOptions {
            cancel: Some(cancel),
            ..InstallOptions::default()
        },
    );
    let error = installer
        .install(&Channel::live(), &ghoul_deploy::NoProgress)
        .await
        .expect_err("cancelled install fails");
    assert!(matches!(error, InstallError::Cancelled));
    let version = VersionHash::new(VERSION).expect("hash");
    assert!(!layout.version_dir(&version).exists());
}

#[tokio::test]
async fn rejects_zip_slip_entries() {
    let archive = zip_with(&[("../escape.txt", "bad")]);
    let package_name = package("content-sky.zip");
    let upload = VersionHash::new(VERSION).expect("hash");
    let manifest = PackageManifest::new(
        0,
        vec![Package::new(
            package_name.clone(),
            Md5Hash::from_hex(&md5_hex(&archive)).expect("digest"),
            u64::try_from(archive.len()).expect("size"),
            16,
        )],
    );
    let fake = Fake {
        client: ClientVersion::new("0.1.0.1", upload.clone(), None),
        manifest,
        files: HashMap::from([(package_name.as_str().to_string(), archive)]),
        fail_first: 0,
        corrupt: false,
        downloads: Arc::new(AtomicUsize::new(0)),
    };
    let temp = tempfile::tempdir().expect("temp dir");
    let layout = Layout::new(temp.path().join("Ghoul"));
    let installer = Installer::new(fake, layout.clone());
    let error = installer
        .install(&Channel::live(), &ghoul_deploy::NoProgress)
        .await
        .expect_err("unsafe entry fails");
    assert!(matches!(error, InstallError::Extract(_)));
    assert!(!layout.versions_dir().join("escape.txt").exists());
}
