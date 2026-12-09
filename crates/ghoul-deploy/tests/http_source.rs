//! The live HTTP source against a local mock server.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use ghoul_core::types::{Channel, PackageName, VersionHash};
use ghoul_deploy::http::{Endpoints, RobloxSource};
use ghoul_deploy::source::DeploymentSource;
use tokio::io::AsyncWrite;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Default)]
struct VecSink(Vec<u8>);

impl AsyncWrite for VecSink {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.0.extend_from_slice(buf);
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

fn source(server: &MockServer) -> RobloxSource {
    RobloxSource::with_endpoints(
        Endpoints::custom(vec![server.uri()], vec![server.uri()]).expect("endpoints"),
    )
    .expect("source")
}

#[tokio::test]
async fn resolves_a_client_version() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/client-version/WindowsPlayer/channel/zcanary"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "version": "0.750.0.7502041",
            "clientVersionUpload": "version-70bb79661b974de9",
            "bootstrapperVersion": ""
        })))
        .mount(&server)
        .await;

    let channel = Channel::new("zcanary").expect("channel");
    let client = source(&server)
        .client_version(&channel)
        .await
        .expect("version resolves");
    assert_eq!(client.version(), "0.750.0.7502041");
    assert_eq!(client.upload().as_str(), "version-70bb79661b974de9");
    assert!(client.bootstrapper().is_none());
}

#[tokio::test]
async fn falls_back_to_the_next_settings_host() {
    let broken = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&broken)
        .await;
    let healthy = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/client-version/WindowsPlayer/channel/LIVE"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "version": "0.750.0.7502041",
            "clientVersionUpload": "version-70bb79661b974de9",
            "bootstrapperVersion": "1.0.0"
        })))
        .mount(&healthy)
        .await;

    let source = RobloxSource::with_endpoints(
        Endpoints::custom(vec![broken.uri(), healthy.uri()], vec![healthy.uri()])
            .expect("endpoints"),
    )
    .expect("source");
    let client = source
        .client_version(&Channel::live())
        .await
        .expect("fallback resolves");
    assert_eq!(client.bootstrapper(), Some("1.0.0"));
}

#[tokio::test]
async fn refuses_a_bad_version_payload() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "version": "0.1",
            "clientVersionUpload": "not-a-hash"
        })))
        .mount(&server)
        .await;
    assert!(
        source(&server)
            .client_version(&Channel::live())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn fetches_a_package_manifest() {
    let server = MockServer::start().await;
    let hash = VersionHash::new("version-70bb79661b974de9").expect("hash");
    let body = "v0\ncontent-sky.zip\n1d0390337d1a4a58e5514be1a9481ad6\n2448711\n4304365\n";
    Mock::given(method("GET"))
        .and(path(format!("/{hash}-rbxPkgManifest.txt")))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(&server)
        .await;

    let manifest = source(&server)
        .package_manifest(&hash)
        .await
        .expect("manifest parses");
    assert_eq!(manifest.packages().len(), 1);
    assert_eq!(manifest.packages()[0].name().as_str(), "content-sky.zip");
}

#[tokio::test]
async fn downloads_a_package() {
    let server = MockServer::start().await;
    let hash = VersionHash::new("version-70bb79661b974de9").expect("hash");
    let package = PackageName::new("content-sky.zip").expect("package");
    Mock::given(method("GET"))
        .and(path(format!("/{hash}-{package}")))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"package bytes".to_vec()))
        .mount(&server)
        .await;

    let mut sink = VecSink::default();
    source(&server)
        .download(&hash, &package, &mut sink)
        .await
        .expect("download succeeds");
    assert_eq!(sink.0, b"package bytes");
}

#[tokio::test]
async fn reports_a_missing_package() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    let hash = VersionHash::new("version-70bb79661b974de9").expect("hash");
    let package = PackageName::new("content-sky.zip").expect("package");
    let mut sink = VecSink::default();
    assert!(
        source(&server)
            .download(&hash, &package, &mut sink)
            .await
            .is_err()
    );
}
