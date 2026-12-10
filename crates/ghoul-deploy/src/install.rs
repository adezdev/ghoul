//! Install and update pipeline.

use std::io;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_util::{StreamExt, stream};
use ghoul_core::manifest::Package;
use ghoul_core::types::{Channel, Md5Hash, PackageName, VersionHash};
use md5::Context as Md5Context;
use tokio::fs;
use tokio::io::{AsyncWrite, AsyncWriteExt};

use crate::extract::{ExtractError, extract_zip};
use crate::source::{ClientVersion, DeploymentSource, SourceError};

const COMPLETE_MARKER: &str = ".ghoul-complete";
const REPORT_STEP: u64 = 512 * 1024;

/// Filesystem layout under the Ghoul data root.
///
/// # Examples
///
/// ```
/// use ghoul_core::types::VersionHash;
/// use ghoul_deploy::install::Layout;
///
/// let layout = Layout::new("D:/Ghoul");
/// let version = VersionHash::new("version-70bb79661b974de9").expect("valid hash");
/// assert!(layout.version_dir(&version).ends_with("version-70bb79661b974de9"));
/// assert!(layout.logs_dir().ends_with("logs"));
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    /// Builds a layout under a data root.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Returns the data root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns the directory that holds installed versions.
    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("Versions")
    }

    /// Returns the directory that holds log files.
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// Returns the directory for one installed version.
    pub fn version_dir(&self, version: &VersionHash) -> PathBuf {
        self.versions_dir().join(version.as_str())
    }

    fn staging_dir(&self, version: &VersionHash) -> PathBuf {
        self.versions_dir()
            .join(format!("{}.partial", version.as_str()))
    }
}

/// Options for one install run.
///
/// # Examples
///
/// ```
/// use ghoul_deploy::install::InstallOptions;
///
/// let options = InstallOptions::default();
/// assert_eq!(options.concurrency, 4);
/// ```
#[derive(Clone, Debug)]
pub struct InstallOptions {
    /// Maximum number of packages that download at the same time.
    pub concurrency: usize,
    /// Number of retries after the first attempt for each package.
    pub retries: u32,
    /// Delay between attempts for one package.
    pub retry_delay: Duration,
    /// Set by the caller to stop before the next package or rename.
    pub cancel: Option<Arc<AtomicBool>>,
}

impl InstallOptions {
    fn is_cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
    }
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            concurrency: 4,
            retries: 2,
            retry_delay: Duration::from_millis(500),
            cancel: None,
        }
    }
}

/// A step in the install pipeline.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum InstallStage {
    /// Resolving the current client version.
    Resolving,
    /// Downloading, verifying and extracting packages.
    Downloading,
    /// Writing the completion marker and removing old versions.
    Finishing,
    /// The version is installed and ready.
    Done,
}

/// One progress snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstallProgress {
    stage: InstallStage,
    downloaded_bytes: u64,
    total_bytes: u64,
    packages_done: usize,
    packages_total: usize,
}

impl InstallProgress {
    /// Returns the current stage.
    pub fn stage(&self) -> InstallStage {
        self.stage
    }

    /// Returns the number of downloaded bytes.
    pub fn downloaded_bytes(&self) -> u64 {
        self.downloaded_bytes
    }

    /// Returns the total download size.
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// Returns the number of completed packages.
    pub fn packages_done(&self) -> usize {
        self.packages_done
    }

    /// Returns the number of packages in the deployment.
    pub fn packages_total(&self) -> usize {
        self.packages_total
    }

    /// Returns the download progress from 0 to 100.
    pub fn percent(&self) -> u8 {
        if self.total_bytes == 0 {
            return 0;
        }
        let percent = self
            .downloaded_bytes
            .min(self.total_bytes)
            .saturating_mul(100)
            / self.total_bytes;
        u8::try_from(percent).unwrap_or(100)
    }
}

/// Receives install progress updates.
///
/// [`ProgressSink::update`] runs on the install task. Implementations must
/// return quickly and must not block.
pub trait ProgressSink: Send + Sync {
    /// Receives one progress update.
    fn update(&self, progress: &InstallProgress);
}

/// A progress sink that ignores every update.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoProgress;

impl ProgressSink for NoProgress {
    fn update(&self, _progress: &InstallProgress) {}
}

/// A completed installation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Installation {
    client: ClientVersion,
    path: PathBuf,
    bytes: u64,
    reused: bool,
}

impl Installation {
    /// Returns the installed client version.
    pub fn client(&self) -> &ClientVersion {
        &self.client
    }

    /// Returns the version directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the download size, or zero when the version was reused.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Returns whether the version was already installed.
    pub fn reused(&self) -> bool {
        self.reused
    }
}

/// Downloads and installs client versions.
///
/// # Examples
///
/// The installer is generic over [`DeploymentSource`], so a test can drive it
/// with a fake and no network.
pub struct Installer<S> {
    source: S,
    layout: Layout,
    options: InstallOptions,
}

impl<S: DeploymentSource> Installer<S> {
    /// Builds an installer with default options.
    pub fn new(source: S, layout: Layout) -> Self {
        Self::with_options(source, layout, InstallOptions::default())
    }

    /// Builds an installer with explicit options.
    pub fn with_options(source: S, layout: Layout, options: InstallOptions) -> Self {
        Self {
            source,
            layout,
            options,
        }
    }

    /// Returns the install layout.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Returns whether a complete installation exists for a version.
    ///
    /// # Errors
    ///
    /// Returns [`InstallError::Io`] if the filesystem cannot be read.
    pub async fn is_installed(&self, version: &VersionHash) -> Result<bool, InstallError> {
        path_exists(&self.layout.version_dir(version).join(COMPLETE_MARKER)).await
    }

    /// Resolves the current version for a channel and installs it.
    ///
    /// # Errors
    ///
    /// Returns [`InstallError`] when the version cannot be resolved, a package
    /// cannot be downloaded or verified, or extraction fails.
    pub async fn install(
        &self,
        channel: &Channel,
        progress: &dyn ProgressSink,
    ) -> Result<Installation, InstallError> {
        if self.options.is_cancelled() {
            return Err(InstallError::Cancelled);
        }
        progress.update(&InstallProgress {
            stage: InstallStage::Resolving,
            downloaded_bytes: 0,
            total_bytes: 0,
            packages_done: 0,
            packages_total: 0,
        });
        tracing::info!(
            channel = channel.as_str(),
            "install: resolving client version"
        );
        let client = self.source.client_version(channel).await?;
        tracing::info!(
            version = client.version(),
            upload = client.upload().as_str(),
            "install: version resolved"
        );
        self.ensure(&client, progress).await
    }

    /// Installs a resolved version unless it is already complete.
    ///
    /// # Errors
    ///
    /// Returns [`InstallError`] when the manifest cannot be fetched, a package
    /// cannot be downloaded or verified, or extraction fails.
    pub async fn ensure(
        &self,
        client: &ClientVersion,
        progress: &dyn ProgressSink,
    ) -> Result<Installation, InstallError> {
        let version_dir = self.layout.version_dir(client.upload());
        let marker = version_dir.join(COMPLETE_MARKER);
        if path_exists(&marker).await? {
            tracing::info!(
                version = client.version(),
                path = %version_dir.display(),
                "install: version is already complete"
            );
            return Ok(Installation {
                client: client.clone(),
                path: version_dir,
                bytes: 0,
                reused: true,
            });
        }

        if self.options.is_cancelled() {
            return Err(InstallError::Cancelled);
        }
        let versions_root = self.layout.versions_dir();
        fs::create_dir_all(&versions_root)
            .await
            .map_err(|source| InstallError::io(&versions_root, source))?;
        remove_dir_if_exists(&version_dir).await?;
        let staging = self.layout.staging_dir(client.upload());
        remove_dir_if_exists(&staging).await?;
        let downloads = staging.join("downloads");
        fs::create_dir_all(&downloads)
            .await
            .map_err(|source| InstallError::io(&downloads, source))?;

        tracing::info!(
            version = client.version(),
            "install: loading package manifest"
        );
        let manifest = self.source.package_manifest(client.upload()).await?;
        let total_bytes = manifest.total_compressed_size();
        tracing::info!(
            packages = manifest.packages().len(),
            bytes = total_bytes,
            "install: manifest loaded"
        );
        let tracker = ProgressTracker::new(progress, total_bytes, manifest.packages().len());
        tracker.emit(InstallStage::Downloading);

        let upload = client.upload();
        let staging_path = staging.as_path();
        let tracker_ref = &tracker;
        let packages = manifest.packages().to_vec();
        let mut downloads = stream::iter(packages)
            .map(|package| async move {
                self.fetch_package(upload, &package, staging_path, tracker_ref)
                    .await
            })
            .buffer_unordered(self.options.concurrency.max(1));
        while let Some(result) = downloads.next().await {
            if let Err(error) = result {
                if matches!(error, InstallError::Cancelled) {
                    cleanup_staging(&staging).await;
                }
                return Err(error);
            }
            if self.options.is_cancelled() {
                cleanup_staging(&staging).await;
                return Err(InstallError::Cancelled);
            }
        }
        if self.options.is_cancelled() {
            cleanup_staging(&staging).await;
            return Err(InstallError::Cancelled);
        }

        tracing::info!(
            version = client.version(),
            path = %version_dir.display(),
            "install: finalizing version"
        );
        tracker.emit(InstallStage::Finishing);
        let marker = staging.join(COMPLETE_MARKER);
        fs::write(&marker, format!("{}\n", client.version()))
            .await
            .map_err(|source| InstallError::io(&marker, source))?;
        fs::rename(&staging, &version_dir)
            .await
            .map_err(|source| InstallError::io(&version_dir, source))?;
        self.remove_old_versions(&version_dir).await?;
        tracker.emit(InstallStage::Done);
        tracing::info!(
            version = client.version(),
            path = %version_dir.display(),
            "install: complete"
        );

        Ok(Installation {
            client: client.clone(),
            path: version_dir,
            bytes: total_bytes,
            reused: false,
        })
    }

    async fn fetch_package(
        &self,
        version: &VersionHash,
        package: &Package,
        staging: &Path,
        tracker: &ProgressTracker<'_>,
    ) -> Result<(), InstallError> {
        let download_path = staging.join("downloads").join(package.name().as_str());
        let attempts = self.options.retries.saturating_add(1);
        for attempt in 1..=attempts {
            if self.options.is_cancelled() {
                return Err(InstallError::Cancelled);
            }
            if attempt > 1 {
                tokio::time::sleep(self.options.retry_delay).await;
            }
            tracing::info!(
                package = %package.name(),
                attempt,
                bytes = package.compressed_size(),
                "install: package download started"
            );
            match self
                .attempt_package(version, package, &download_path, tracker)
                .await
            {
                Ok(()) => {
                    tracing::info!(
                        package = %package.name(),
                        bytes = package.compressed_size(),
                        "install: package verified"
                    );
                    self.place_package(package, staging, &download_path).await?;
                    tracker.package_done();
                    return Ok(());
                }
                Err(InstallError::Cancelled) => return Err(InstallError::Cancelled),
                Err(error) if attempt < attempts && !self.options.is_cancelled() => {
                    tracing::warn!(
                        package = %package.name(),
                        attempt,
                        %error,
                        "package attempt failed"
                    );
                }
                Err(error) => {
                    return Err(InstallError::Download {
                        package: package.name().clone(),
                        attempts,
                        source: Box::new(error),
                    });
                }
            }
        }
        Ok(())
    }

    async fn place_package(
        &self,
        package: &Package,
        staging: &Path,
        download_path: &Path,
    ) -> Result<(), InstallError> {
        if package
            .name()
            .as_str()
            .to_ascii_lowercase()
            .ends_with(".zip")
        {
            tracing::info!(package = %package.name(), "install: extracting package");
            let zip = download_path.to_path_buf();
            let destination = staging.to_path_buf();
            let name = package.name().clone();
            tokio::task::spawn_blocking(move || extract_zip(&zip, &destination, &name))
                .await
                .map_err(|error| InstallError::Task {
                    message: error.to_string(),
                })??;
            if let Err(error) = fs::remove_file(download_path).await {
                tracing::debug!(package = %package.name(), %error, "could not remove package archive");
            }
            tracing::info!(package = %package.name(), "install: package extracted");
        } else {
            let target = staging.join(package.name().as_str());
            fs::rename(download_path, &target)
                .await
                .map_err(|source| InstallError::io(&target, source))?;
            tracing::info!(package = %package.name(), "install: package moved");
        }
        Ok(())
    }

    async fn attempt_package(
        &self,
        version: &VersionHash,
        package: &Package,
        download_path: &Path,
        tracker: &ProgressTracker<'_>,
    ) -> Result<(), InstallError> {
        let file = fs::File::create(download_path)
            .await
            .map_err(|source| InstallError::io(download_path, source))?;
        let mut writer = DownloadWriter::new(file, tracker, self.options.cancel.clone());
        let download = self.source.download(version, package.name(), &mut writer);
        tokio::select! {
            result = download => result?,
            () = wait_cancelled(self.options.cancel.clone()) => {
                return Err(InstallError::Cancelled);
            }
        }
        writer
            .flush()
            .await
            .map_err(|source| InstallError::io(download_path, source))?;
        writer
            .shutdown()
            .await
            .map_err(|source| InstallError::io(download_path, source))?;
        let (written, digest) = writer.finish();

        if written != package.compressed_size() {
            return Err(InstallError::Incomplete {
                package: package.name().clone(),
                written,
                expected: package.compressed_size(),
            });
        }
        if digest != package.md5().to_hex() {
            return Err(InstallError::HashMismatch {
                package: package.name().clone(),
                expected: package.md5(),
                actual: digest,
            });
        }
        Ok(())
    }

    async fn remove_old_versions(&self, keep: &Path) -> Result<(), InstallError> {
        let versions = self.layout.versions_dir();
        let mut entries = fs::read_dir(&versions)
            .await
            .map_err(|source| InstallError::io(&versions, source))?;
        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|source| InstallError::io(&versions, source))?
        {
            let path = entry.path();
            if path == keep {
                continue;
            }
            let name = entry.file_name();
            if name.to_string_lossy().ends_with(".partial") {
                continue;
            }
            let is_dir = entry
                .file_type()
                .await
                .map_err(|source| InstallError::io(&path, source))?
                .is_dir();
            if !is_dir {
                continue;
            }
            match fs::remove_dir_all(&path).await {
                Ok(()) => tracing::info!(path = %path.display(), "removed old version"),
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "could not remove old version");
                }
            }
        }
        Ok(())
    }
}

/// Error returned by the install pipeline.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InstallError {
    /// The deployment source failed.
    #[error(transparent)]
    Source(#[from] SourceError),
    /// A package has fewer bytes than the manifest says.
    #[error("package {package} was downloaded with {written} bytes, expected {expected}")]
    Incomplete {
        /// The package being installed.
        package: PackageName,
        /// The number of bytes received.
        written: u64,
        /// The expected number of bytes.
        expected: u64,
    },
    /// A package digest does not match the manifest.
    #[error("package {package} failed hash verification: expected {expected}, got {actual}")]
    HashMismatch {
        /// The package being installed.
        package: PackageName,
        /// The digest from the manifest.
        expected: Md5Hash,
        /// The digest of the downloaded data.
        actual: String,
    },
    /// Every attempt for a package failed.
    #[error("package {package} failed after {attempts} attempts: {source}")]
    Download {
        /// The package being installed.
        package: PackageName,
        /// The number of attempts.
        attempts: u32,
        /// The last error.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A filesystem operation failed.
    #[error("I/O error at {path}: {source}")]
    Io {
        /// The path involved.
        path: PathBuf,
        /// The filesystem error.
        #[source]
        source: io::Error,
    },
    /// A package could not be extracted.
    #[error(transparent)]
    Extract(#[from] ExtractError),
    /// A blocking extraction task stopped.
    #[error("a package task failed: {message}")]
    Task {
        /// The task error message.
        message: String,
    },
    /// The caller stopped the install. A partial staging directory may remain.
    #[error("the install was cancelled")]
    Cancelled,
}

impl InstallError {
    fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

struct ProgressTracker<'s> {
    sink: &'s dyn ProgressSink,
    total_bytes: u64,
    downloaded: AtomicU64,
    packages_done: AtomicUsize,
    packages_total: usize,
    last_report: AtomicU64,
}

impl<'s> ProgressTracker<'s> {
    fn new(sink: &'s dyn ProgressSink, total_bytes: u64, packages_total: usize) -> Self {
        Self {
            sink,
            total_bytes,
            downloaded: AtomicU64::new(0),
            packages_done: AtomicUsize::new(0),
            packages_total,
            last_report: AtomicU64::new(0),
        }
    }

    fn snapshot(&self, stage: InstallStage) -> InstallProgress {
        InstallProgress {
            stage,
            downloaded_bytes: self.downloaded.load(Ordering::Relaxed),
            total_bytes: self.total_bytes,
            packages_done: self.packages_done.load(Ordering::Relaxed),
            packages_total: self.packages_total,
        }
    }

    fn emit(&self, stage: InstallStage) {
        self.sink.update(&self.snapshot(stage));
    }

    fn add_bytes(&self, bytes: u64) {
        let total = self
            .downloaded
            .fetch_add(bytes, Ordering::Relaxed)
            .saturating_add(bytes);
        let last = self.last_report.load(Ordering::Relaxed);
        if (total.saturating_sub(last) >= REPORT_STEP || total >= self.total_bytes)
            && self
                .last_report
                .compare_exchange(last, total, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            self.emit(InstallStage::Downloading);
        }
    }

    fn package_done(&self) {
        self.packages_done.fetch_add(1, Ordering::Relaxed);
        self.emit(InstallStage::Downloading);
    }
}

struct DownloadWriter<'w, 's, W> {
    inner: W,
    hasher: Md5Context,
    written: u64,
    tracker: &'w ProgressTracker<'s>,
    cancel: Option<Arc<AtomicBool>>,
}

impl<'w, 's, W> DownloadWriter<'w, 's, W> {
    fn new(inner: W, tracker: &'w ProgressTracker<'s>, cancel: Option<Arc<AtomicBool>>) -> Self {
        Self {
            inner,
            hasher: Md5Context::new(),
            written: 0,
            tracker,
            cancel,
        }
    }

    fn finish(self) -> (u64, String) {
        (self.written, format!("{:x}", self.hasher.finalize()))
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for DownloadWriter<'_, '_, W> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this
            .cancel
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
        {
            return Poll::Ready(Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "the install was cancelled",
            )));
        }
        match Pin::new(&mut this.inner).poll_write(cx, buf) {
            Poll::Ready(Ok(written)) => {
                let chunk = buf.get(..written).unwrap_or_default();
                this.hasher.consume(chunk);
                let count = u64::try_from(written).unwrap_or_default();
                this.written = this.written.saturating_add(count);
                this.tracker.add_bytes(count);
                Poll::Ready(Ok(written))
            }
            other => other,
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

async fn wait_cancelled(cancel: Option<Arc<AtomicBool>>) {
    let Some(flag) = cancel else {
        std::future::pending::<()>().await;
        return;
    };
    while !flag.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn cleanup_staging(staging: &Path) {
    tracing::info!(path = %staging.display(), "install: cancelled; removing partial files");
    match fs::remove_dir_all(staging).await {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(%error, path = %staging.display(), "could not remove partial files");
        }
    }
}

async fn path_exists(path: &Path) -> Result<bool, InstallError> {
    fs::try_exists(path)
        .await
        .map_err(|source| InstallError::io(path, source))
}

async fn remove_dir_if_exists(path: &Path) -> Result<(), InstallError> {
    match fs::remove_dir_all(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(InstallError::io(path, source)),
    }
}
