//! Deployment service access behind a trait.

use std::future::Future;

use ghoul_core::manifest::PackageManifest;
use ghoul_core::types::{Channel, PackageName, VersionHash};
use tokio::io::AsyncWrite;

/// A client deployment resolved for a channel.
///
/// # Examples
///
/// ```
/// use ghoul_core::types::VersionHash;
/// use ghoul_deploy::source::ClientVersion;
///
/// let upload = VersionHash::new("version-70bb79661b974de9").expect("valid hash");
/// let client = ClientVersion::new("0.750.0.7502041", upload, None);
/// assert_eq!(client.version(), "0.750.0.7502041");
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientVersion {
    version: String,
    upload: VersionHash,
    bootstrapper: Option<String>,
}

impl ClientVersion {
    /// Builds a client version.
    pub fn new(
        version: impl Into<String>,
        upload: VersionHash,
        bootstrapper: Option<String>,
    ) -> Self {
        Self {
            version: version.into(),
            upload,
            bootstrapper,
        }
    }

    /// Returns the display version, for example `0.750.0.7502041`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Returns the version upload hash used in URLs and directory names.
    pub fn upload(&self) -> &VersionHash {
        &self.upload
    }

    /// Returns the bootstrapper version when the service reports one.
    pub fn bootstrapper(&self) -> Option<&str> {
        self.bootstrapper.as_deref()
    }
}

/// A source of deployment data and packages.
///
/// Implementations must be safe to use from several tasks at once. The live
/// implementation is [`crate::RobloxSource`]; tests use a fake.
pub trait DeploymentSource: Send + Sync {
    /// Resolves the current client version for a channel.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] when the service cannot be reached, returns an
    /// error status, or sends a response this crate cannot read.
    fn client_version(
        &self,
        channel: &Channel,
    ) -> impl Future<Output = Result<ClientVersion, SourceError>> + Send;

    /// Fetches the package manifest for a version.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] when the manifest cannot be fetched or parsed.
    fn package_manifest(
        &self,
        version: &VersionHash,
    ) -> impl Future<Output = Result<PackageManifest, SourceError>> + Send;

    /// Streams one package into a sink.
    ///
    /// The sink receives the raw package bytes. The caller verifies the digest
    /// and may call this method again with a new sink to retry.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] when the package cannot be fetched or written.
    fn download(
        &self,
        version: &VersionHash,
        package: &PackageName,
        sink: &mut (dyn AsyncWrite + Unpin + Send),
    ) -> impl Future<Output = Result<(), SourceError>> + Send;
}

/// Error returned by a deployment source.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SourceError {
    /// The HTTP client could not be built.
    #[error("the HTTP client could not be created: {0}")]
    Client(#[source] reqwest::Error),
    /// A request failed before a response arrived.
    #[error("request to {url} failed: {source}")]
    Request {
        /// The requested URL.
        url: String,
        /// The transport error.
        #[source]
        source: reqwest::Error,
    },
    /// The service returned a non-success status.
    #[error("request to {url} returned status {status}")]
    Status {
        /// The requested URL.
        url: String,
        /// The HTTP status code.
        status: u16,
    },
    /// A request or body stopped making progress.
    #[error("transfer from {url} stalled for {seconds} seconds")]
    Stalled {
        /// The requested URL.
        url: String,
        /// The stall timeout in seconds.
        seconds: u64,
    },
    /// A text response is larger than expected.
    #[error("response from {url} is too large")]
    TooLarge {
        /// The requested URL.
        url: String,
    },
    /// A text response is not UTF-8.
    #[error("response from {url} is not UTF-8")]
    Encoding {
        /// The requested URL.
        url: String,
    },
    /// A JSON response is invalid.
    #[error("response from {url} is not valid JSON: {source}")]
    Json {
        /// The requested URL.
        url: String,
        /// The parse error.
        #[source]
        source: serde_json::Error,
    },
    /// A JSON response lacks the expected fields.
    #[error("response from {url} is missing the expected fields")]
    Shape {
        /// The requested URL.
        url: String,
    },
    /// A package manifest is invalid.
    #[error("package manifest from {url} is invalid: {source}")]
    Manifest {
        /// The requested URL.
        url: String,
        /// The parse error.
        #[source]
        source: ghoul_core::ManifestError,
    },
    /// Writing the package to the sink failed.
    #[error("writing the package failed: {0}")]
    Io(#[from] std::io::Error),
    /// No endpoint is configured.
    #[error("no deployment endpoints are configured")]
    NoEndpoints,
    /// An endpoint is not an HTTP URL.
    #[error("`{0}` is not an http or https URL")]
    InvalidEndpoint(String),
}
