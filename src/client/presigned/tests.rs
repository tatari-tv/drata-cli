#![allow(clippy::unwrap_used)]
use super::*;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SIGNED_QUERY: &str = "X-Amz-Signature=deadbeef&X-Amz-Credential=AKIA";

#[test]
fn redact_url_drops_query_and_fragment() {
    assert_eq!(
        redact_url("https://b.s3.amazonaws.com/a/b.txt?X-Amz-Signature=s#frag"),
        "https://b.s3.amazonaws.com/a/b.txt"
    );
    assert_eq!(redact_url("https://h/k#frag"), "https://h/k");
}

#[test]
fn redact_url_without_query_is_unchanged() {
    assert_eq!(redact_url("https://h/k.txt"), "https://h/k.txt");
    assert_eq!(redact_url(""), "");
}

#[tokio::test]
async fn put_sends_caller_headers_and_bytes_only() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/bucket/k.txt"))
        .and(header("content-type", "text/plain"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;

    let url = format!("{}/bucket/k.txt?{SIGNED_QUERY}", server.uri());
    let headers = vec![("Content-Type".to_string(), "text/plain".to_string())];
    put_presigned(Method::PUT, &url, &headers, b"hello".to_vec())
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].headers.get("authorization").is_none());
    assert_eq!(requests[0].body, b"hello");
    // The signed query reaches the server untouched.
    assert_eq!(requests[0].url.query(), Some(SIGNED_QUERY));
}

#[tokio::test]
async fn put_error_carries_raw_body_and_redacted_url() {
    let server = MockServer::start().await;
    let xml = "<?xml version=\"1.0\"?><Error><Code>SignatureDoesNotMatch</Code></Error>";
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(403).set_body_string(xml))
        .mount(&server)
        .await;

    let url = format!("{}/bucket/k.txt?{SIGNED_QUERY}", server.uri());
    let err = put_presigned(Method::PUT, &url, &[], Vec::new()).await.unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("403"), "{msg}");
    assert!(msg.contains("SignatureDoesNotMatch"), "{msg}");
    assert!(msg.contains(&format!("PUT {}/bucket/k.txt", server.uri())), "{msg}");
    assert!(!msg.contains("X-Amz"), "signature leaked: {msg}");
    assert!(!msg.contains("k.txt?"), "query leaked: {msg}");
}

#[tokio::test]
async fn put_does_not_follow_redirects() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/bucket/k.txt"))
        .respond_with(ResponseTemplate::new(307).insert_header("location", "/elsewhere"))
        .mount(&server)
        .await;

    let url = format!("{}/bucket/k.txt?{SIGNED_QUERY}", server.uri());
    let err = put_presigned(Method::PUT, &url, &[], Vec::new()).await.unwrap_err();
    assert!(format!("{err:#}").contains("307"));
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "redirect must not be followed");
}

#[tokio::test]
async fn transport_error_hides_the_query() {
    // Port 9 on localhost: nothing listens, so the connect fails.
    let url = format!("http://127.0.0.1:9/bucket/k.txt?{SIGNED_QUERY}");
    let err = put_presigned(Method::PUT, &url, &[], Vec::new()).await.unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("http://127.0.0.1:9/bucket/k.txt"), "{msg}");
    assert!(!msg.contains("X-Amz"), "signature leaked: {msg}");
}

#[tokio::test]
async fn get_to_file_writes_the_body_with_no_authorization() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/bucket/report.pdf"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"%PDF-1.7 bytes".to_vec()))
        .expect(1)
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("report.pdf");

    let url = format!("{}/bucket/report.pdf?{SIGNED_QUERY}", server.uri());
    let n = get_to_file(&url, &dest, false).await.unwrap();

    assert_eq!(n, 14);
    assert_eq!(std::fs::read(&dest).unwrap(), b"%PDF-1.7 bytes");
    assert!(!partial_path(&dest).exists(), "partial file renamed away");
    let requests = server.received_requests().await.unwrap();
    assert!(requests[0].headers.get("authorization").is_none());
    assert_eq!(requests[0].url.query(), Some(SIGNED_QUERY));
}

#[tokio::test]
async fn get_to_file_refuses_an_existing_dest_without_force() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out.pdf");
    std::fs::write(&dest, b"keep me").unwrap();

    let url = format!("{}/bucket/out.pdf?{SIGNED_QUERY}", server.uri());
    let err = get_to_file(&url, &dest, false).await.unwrap_err().to_string();

    assert!(err.contains("already exists") && err.contains("--force"), "{err}");
    assert_eq!(std::fs::read(&dest).unwrap(), b"keep me");
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "nothing requested"
    );
}

#[tokio::test]
async fn get_to_file_with_force_overwrites() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"new".to_vec()))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out.pdf");
    std::fs::write(&dest, b"old").unwrap();

    let url = format!("{}/bucket/out.pdf?{SIGNED_QUERY}", server.uri());
    get_to_file(&url, &dest, true).await.unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"new");
}

#[tokio::test]
async fn get_to_file_error_hides_the_query_and_leaves_no_file() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(403).set_body_string("<Error><Code>AccessDenied</Code></Error>"))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out.pdf");

    let url = format!("{}/bucket/out.pdf?{SIGNED_QUERY}", server.uri());
    let msg = format!("{:#}", get_to_file(&url, &dest, false).await.unwrap_err());

    assert!(msg.contains("403") && msg.contains("AccessDenied"), "{msg}");
    assert!(!msg.contains("X-Amz-Signature"), "signature leaked: {msg}");
    assert!(!dest.exists() && !partial_path(&dest).exists());
}

#[test]
fn partial_path_appends_to_the_file_name() {
    assert_eq!(
        partial_path(std::path::Path::new("/tmp/a.pdf")),
        std::path::PathBuf::from("/tmp/a.pdf.partial")
    );
}
