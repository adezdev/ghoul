//! Live deployment source for the Roblox CDN.

use std::future::Future;
use std::time::Duration;

use ghoul_core::manifest::{PackageManifest, parse_manifest};
use ghoul_core::types::{Channel, PackageName, VersionHash};
use serde::Deserialize;
use tokio::io::AsyncWriteExt;

use crate::source::{ClientVersion, DeploymentSource, SourceError};

const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Base URLs for the deployment service.
///
/// The first URL in each list is tried first. A later URL is used when an
/// earlier one fails before a response body arrives.
///
/// # Examples
///
/// ```
/// use ghoul_deploy::http::Endpoints;
///
/// let endpoints = Endpoints::live();
/// assert_eq!(endpoints.settings()[0], "https://clientsettingscdn.roblox.com");
/// assert!(Endpoints::custom(Vec::new(), Vec::new()).is_err());
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Endpoints {
    settings: Vec<String>,
    cdn: Vec<String>,
}

impl Endpoints {
    /// Returns the live endpoints.
    ///
    /// The settings hosts and the three CDN hosts were verified on
    /// 2026-12-09; see `docs/architecture.md`.
    pub fn live() -> Self {
        Self {
            settings: vec![
                "https://clientsettingscdn.roblox.com".to_string(),
                "https://clientsettings.roblox.com".to_string(),
            ],
            cdn: vec![
                "https://setup.rbxcdn.com".to_string(),
                "https://setup-aws.rbxcdn.com".to_string(),
                "https://setup-ak.rbxcdn.com".to_string(),
            ],
        }
    }

    /// Builds endpoint lists for a local mirror or a test server.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError::InvalidEndpoint`] if a URL is not absolute http
    /// or https, and [`SourceError::NoEndpoints`] if either list is empty.
    pub fn custom(settings: Vec<String>, cdn: Vec<String>) -> Result<Self, SourceError> {
        if settings.is_empty() || cdn.is_empty() {
            return Err(SourceError::NoEndpoints);
        }
        let settings = settings
            .into_iter()
            .map(|base| normalize(&base))
            .collect::<Result<Vec<_>, _>>()?;
        let cdn = cdn
            .into_iter()
            .map(|base| normalize(&base))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { settings, cdn })
    }

    /// Returns the settings service base URLs.
    pub fn settings(&self) -> &[String] {
        &self.settings
    }

    /// Returns the CDN base URLs.
    pub fn cdn(&self) -> &[String] {
        &self.cdn
    }
}

fn normalize(base: &str) -> Result<String, SourceError> {
    let trimmed = base.trim_end_matches('/');
    if (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        && trimmed.len() > "https://".len()
    {
        Ok(trimmed.to_string())
    } else {
        Err(SourceError::InvalidEndpoint(base.to_string()))
    }
}

/// The live deployment source.
///
/// # Examples
///
/// ```
/// use ghoul_deploy::http::{Endpoints, RobloxSource};
///
/// let source = RobloxSource::with_endpoints(Endpoints::live()).expect("client");
/// assert_eq!(source.endpoints().cdn().len(), 3);
/// ```
#[derive(Clone, Debug)]
pub struct RobloxSource {
    client: reqwest::Client,
    endpoints: Endpoints,
    stall_timeout: Duration,
}

impl RobloxSource {
    /// Builds a source for the live endpoints.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError::Client`] if the HTTP client cannot be created.
    pub fn new() -> Result<Self, SourceError> {
        Self::with_endpoints(Endpoints::live())
    }

    /// Builds a source for custom endpoints.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError::Client`] if the HTTP client cannot be created.
    pub fn with_endpoints(endpoints: Endpoints) -> Result<Self, SourceError> {
        Self::with_timeouts(endpoints, CONNECT_TIMEOUT, STALL_TIMEOUT)
    }

    /// Builds a source with explicit connect and stall timeouts.
    ///
    /// The stall timeout applies to a request that has not answered yet and
    /// to every body chunk after the response starts. Tests use a short value
    /// to drive a stalled transfer without waiting.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError::Client`] if the HTTP client cannot be created.
    pub fn with_timeouts(
        endpoints: Endpoints,
        connect_timeout: Duration,
        stall_timeout: Duration,
    ) -> Result<Self, SourceError> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("ghoul/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(connect_timeout)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(SourceError::Client)?;
        Ok(Self {
            client,
            endpoints,
            stall_timeout,
        })
    }

    fn stalled(&self, url: &str) -> SourceError {
        SourceError::Stalled {
            url: url.to_string(),
            seconds: self.stall_timeout.as_secs(),
        }
    }

    async fn send(&self, url: &str) -> Result<reqwest::Response, SourceError> {
        let response = tokio::time::timeout(self.stall_timeout, self.client.get(url).send())
            .await
            .map_err(|_| self.stalled(url))?
            .map_err(|source| SourceError::Request {
                url: url.to_string(),
                source,
            })?;
        Ok(response)
    }

    /// Returns the configured endpoints.
    pub fn endpoints(&self) -> &Endpoints {
        &self.endpoints
    }

    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceError> {
        let response = self.send(url).await?;
        if !response.status().is_success() {
            return Err(SourceError::Status {
                url: url.to_string(),
                status: response.status().as_u16(),
            });
        }
        if response
            .content_length()
            .is_some_and(|length| length > MAX_TEXT_BYTES)
        {
            return Err(SourceError::TooLarge {
                url: url.to_string(),
            });
        }
        tokio::time::timeout(self.stall_timeout, response.bytes())
            .await
            .map_err(|_| self.stalled(url))?
            .map_err(|source| SourceError::Request {
                url: url.to_string(),
                source,
            })
            .map(|bytes| bytes.to_vec())
    }

    async fn fetch_first(&self, bases: &[String], path: &str) -> Result<Fetched, SourceError> {
        let mut last_error = None;
        for base in bases {
            let url = format!("{base}/{path}");
            match self.fetch(&url).await {
                Ok(body) => return Ok(Fetched { url, body }),
                Err(error) => {
                    tracing::debug!(%url, %error, "endpoint attempt failed");
                    last_error = Some(error);
                }
            }
        }
        Err(last_error.unwrap_or(SourceError::NoEndpoints))
    }

    async fn open(&self, path: &str) -> Result<(String, reqwest::Response), SourceError> {
        let mut last_error = None;
        for base in &self.endpoints.cdn {
            let url = format!("{base}/{path}");
            match self.send(&url).await {
                Ok(response) if response.status().is_success() => return Ok((url, response)),
                Ok(response) => {
                    last_error = Some(SourceError::Status {
                        url,
                        status: response.status().as_u16(),
                    });
                }
                Err(source) => {
                    last_error = Some(source);
                }
            }
        }
        Err(last_error.unwrap_or(SourceError::NoEndpoints))
    }
}

struct Fetched {
    url: String,
    body: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireClientVersion {
    version: String,
    client_version_upload: String,
    #[serde(default)]
    bootstrapper_version: String,
}

impl DeploymentSource for RobloxSource {
    fn client_version(
        &self,
        channel: &Channel,
    ) -> impl Future<Output = Result<ClientVersion, SourceError>> + Send {
        let path = format!(
            "v2/client-version/WindowsPlayer/channel/{}",
            channel.as_str()
        );
        async move {
            let fetched = self.fetch_first(&self.endpoints.settings, &path).await?;
            let wire: WireClientVersion =
                serde_json::from_slice(&fetched.body).map_err(|source| SourceError::Json {
                    url: fetched.url.clone(),
                    source,
                })?;
            let upload =
                VersionHash::new(wire.client_version_upload).map_err(|_| SourceError::Shape {
                    url: fetched.url.clone(),
                })?;
            let bootstrapper = Some(wire.bootstrapper_version).filter(|value| !value.is_empty());
            Ok(ClientVersion::new(wire.version, upload, bootstrapper))
        }
    }

    fn package_manifest(
        &self,
        version: &VersionHash,
    ) -> impl Future<Output = Result<PackageManifest, SourceError>> + Send {
        let path = format!("{version}-rbxPkgManifest.txt");
        async move {
            let fetched = self.fetch_first(&self.endpoints.cdn, &path).await?;
            let text = String::from_utf8(fetched.body).map_err(|_| SourceError::Encoding {
                url: fetched.url.clone(),
            })?;
            parse_manifest(&text).map_err(|source| SourceError::Manifest {
                url: fetched.url,
                source,
            })
        }
    }

    fn download(
        &self,
        version: &VersionHash,
        package: &PackageName,
        sink: &mut (dyn tokio::io::AsyncWrite + Unpin + Send),
    ) -> impl Future<Output = Result<(), SourceError>> + Send {
        let path = format!("{version}-{package}");
        async move {
            let (url, mut response) = self.open(&path).await?;
            loop {
                let next = tokio::time::timeout(self.stall_timeout, response.chunk())
                    .await
                    .map_err(|_| self.stalled(&url))?
                    .map_err(|source| SourceError::Request {
                        url: url.clone(),
                        source,
                    })?;
                let Some(chunk) = next else {
                    break;
                };
                sink.write_all(&chunk).await?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Endpoints, normalize};

    #[test]
    fn normalizes_trailing_slashes() {
        assert_eq!(
            normalize("https://example.com/").expect("valid"),
            "https://example.com"
        );
        assert!(normalize("ftp://example.com").is_err());
        assert!(normalize("").is_err());
    }

    #[test]
    fn rejects_empty_endpoint_lists() {
        assert!(Endpoints::custom(Vec::new(), vec!["https://example.com".to_string()]).is_err());
        assert!(Endpoints::custom(vec!["https://example.com".to_string()], Vec::new()).is_err());
    }
}
