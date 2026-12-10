//! Stalled downloads fail on time and cancelling removes partial files.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ghoul_core::types::{Channel, PackageName, VersionHash};
use ghoul_deploy::NoProgress;
use ghoul_deploy::http::{Endpoints, RobloxSource};
use ghoul_deploy::install::{InstallError, InstallOptions, Installer, Layout};
use ghoul_deploy::source::{DeploymentSource as _, SourceError};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const VERSION: &str = "version-0123456789abcdef";
const PACKAGE: &str = "content-sky.zip";

async fn stub_deployment(server: &MockServer, delay: Duration) {
    Mock::given(method("GET"))
        .and(path("/v2/client-version/WindowsPlayer/channel/LIVE"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "version": "0.1.0.1",
            "clientVersionUpload": VERSION,
            "bootstrapperVersion": ""
        })))
        .mount(server)
        .await;
    let manifest = format!(
        "v0\n{PACKAGE}\n{}\n1024\n1024\n",
        "d41d8cd98f00b204e9800998ecf8427e"
    );
    Mock::given(method("GET"))
        .and(path(format!("/{VERSION}-rbxPkgManifest.txt")))
        .respond_with(ResponseTemplate::new(200).set_body_string(manifest))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/{VERSION}-{PACKAGE}")))
        .respond_with(ResponseTemplate::new(200).set_delay(delay))
        .mount(server)
        .await;
}

fn source(server: &MockServer, stall: Duration) -> RobloxSource {
    let base = server.uri();
    RobloxSource::with_timeouts(
        Endpoints::custom(vec![base.clone()], vec![base]).expect("endpoints"),
        Duration::from_secs(1),
        stall,
    )
    .expect("source")
}

fn options(cancel: Option<Arc<AtomicBool>>) -> InstallOptions {
    InstallOptions {
        concurrency: 1,
        retries: 0,
        retry_delay: Duration::from_millis(1),
        cancel,
    }
}

#[tokio::test]
async fn a_stalled_download_times_out_with_a_clear_error() {
    let server = MockServer::start().await;
    stub_deployment(&server, Duration::from_secs(10)).await;
    let temp = tempfile::tempdir().expect("temp dir");
    let layout = Layout::new(temp.path());
    let started = Instant::now();
    let installer = Installer::with_options(
        source(&server, Duration::from_secs(1)),
        layout,
        options(None),
    );

    let error = installer
        .install(&Channel::live(), &NoProgress)
        .await
        .expect_err("a stalled package fails");
    assert!(started.elapsed() < Duration::from_secs(5));
    match &error {
        InstallError::Download {
            package, source, ..
        } => {
            assert_eq!(package.as_str(), PACKAGE);
            assert!(
                matches!(
                    source.downcast_ref::<InstallError>(),
                    Some(InstallError::Source(SourceError::Stalled { .. }))
                ),
                "unexpected error: {error}"
            );
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[tokio::test]
async fn cancelling_a_stalled_download_removes_partial_files() {
    let server = MockServer::start().await;
    stub_deployment(&server, Duration::from_secs(10)).await;
    let temp = tempfile::tempdir().expect("temp dir");
    let layout = Layout::new(temp.path());
    let cancel = Arc::new(AtomicBool::new(false));
    let installer = Installer::with_options(
        source(&server, Duration::from_secs(1)),
        layout.clone(),
        options(Some(Arc::clone(&cancel))),
    );

    let task = tokio::spawn(async move { installer.install(&Channel::live(), &NoProgress).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let started = Instant::now();
    cancel.store(true, Ordering::SeqCst);
    let result = tokio::time::timeout(Duration::from_secs(3), task)
        .await
        .expect("cancel returns before the stall timeout")
        .expect("install task");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(matches!(result, Err(InstallError::Cancelled)));
    let staging = layout.versions_dir().join(format!("{VERSION}.partial"));
    assert!(!staging.exists(), "partial files were removed");
}

#[tokio::test]
async fn a_stall_after_the_first_chunk_times_out() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener");
    let address = listener.local_addr().expect("address");
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.expect("accept");
        let mut request = [0_u8; 1024];
        let _ = socket.read(&mut request).await;
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1048576\r\n\r\n")
            .await
            .expect("headers");
        socket.write_all(&[0_u8; 4096]).await.expect("first chunk");
        tokio::time::sleep(Duration::from_secs(5)).await;
    });
    let base = format!("http://{address}");
    let source = RobloxSource::with_timeouts(
        Endpoints::custom(vec![base.clone()], vec![base]).expect("endpoints"),
        Duration::from_secs(1),
        Duration::from_secs(1),
    )
    .expect("source");
    let version = VersionHash::new(VERSION).expect("version");
    let package = PackageName::new(PACKAGE).expect("package");
    let mut sink = tokio::io::sink();
    let error = source
        .download(&version, &package, &mut sink)
        .await
        .expect_err("a body that stops fails");
    assert!(matches!(error, SourceError::Stalled { .. }));
    server.abort();
}
