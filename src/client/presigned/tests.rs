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
    assert_eq!(files_in(dir.path()), ["report.pdf"], "no partial file left");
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
    assert!(files_in(dir.path()).is_empty(), "no file, no partial");
}

#[test]
fn partial_path_appends_the_tag_to_the_file_name() {
    assert_eq!(
        partial_path(std::path::Path::new("/tmp/a.pdf"), "t1"),
        std::path::PathBuf::from("/tmp/a.pdf.t1.partial")
    );
}

/// The file names in `dir`, sorted.
fn files_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

/// Audit round 3, fold 7: a `dest` another writer creates while the body is
/// in flight is not replaced without `force`; the download fails naming it
/// and leaves no partial file.
#[tokio::test]
async fn get_to_file_refuses_a_dest_that_appeared_during_the_download() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(b"downloaded".to_vec())
                .set_delay(std::time::Duration::from_millis(400)),
        )
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out.pdf");
    let url = format!("{}/bucket/out.pdf?{SIGNED_QUERY}", server.uri());

    let download = tokio::spawn({
        let dest = dest.clone();
        async move { get_to_file(&url, &dest, false).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    std::fs::write(&dest, b"other writer").unwrap();
    let err = download.await.unwrap().unwrap_err().to_string();

    assert!(
        err.contains("appeared during the download") && err.contains("--force"),
        "{err}"
    );
    assert_eq!(std::fs::read(&dest).unwrap(), b"other writer");
    assert_eq!(files_in(dir.path()), ["out.pdf"], "no partial file left");
}

/// Two downloads to one `dest` at once: each writes its own partial file, one
/// publishes, the other refuses; the published file is one whole body.
#[tokio::test]
async fn concurrent_downloads_to_one_dest_never_share_a_partial_file() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(b"0123456789".repeat(1000))
                .set_delay(std::time::Duration::from_millis(200)),
        )
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out.pdf");
    let url = format!("{}/bucket/out.pdf?{SIGNED_QUERY}", server.uri());

    let (a, b) = tokio::join!(get_to_file(&url, &dest, false), get_to_file(&url, &dest, false));
    assert_eq!(
        [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count(),
        1,
        "exactly one publishes: {a:?} {b:?}"
    );
    assert_eq!(std::fs::read(&dest).unwrap(), b"0123456789".repeat(1000));
    assert_eq!(files_in(dir.path()), ["out.pdf"], "no partial file left");
}

#[test]
fn scrub_query_values_removes_raw_and_decoded_values() {
    let url = "https://s3.test/k.pdf?X-Amz-Credential=AKIA%2F20260101%2Fus&X-Amz-Signature=deadbeefcafe&x=1";
    let body = "<CanonicalQueryString>X-Amz-Credential=AKIA%2F20260101%2Fus</CanonicalQueryString>\
                <Credential>AKIA/20260101/us</Credential><Sig>deadbeefcafe</Sig><x>1</x>";
    let out = scrub_query_values(body, url);
    assert!(!out.contains("deadbeefcafe") && !out.contains("AKIA"), "{out}");
    assert!(out.contains("<x>1</x>"), "short values stay: {out}");
    assert_eq!(scrub_query_values("plain", "https://h/k"), "plain");
}

#[tokio::test]
async fn get_to_file_error_body_echoing_the_query_is_scrubbed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(403).set_body_string(format!(
            "<Error><Code>SignatureDoesNotMatch</Code><CanonicalRequest>GET /bucket/out.pdf {SIGNED_QUERY}</CanonicalRequest></Error>"
        )))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let url = format!("{}/bucket/out.pdf?{SIGNED_QUERY}", server.uri());
    let msg = format!(
        "{:#}",
        get_to_file(&url, &dir.path().join("o.pdf"), false).await.unwrap_err()
    );
    assert!(msg.contains("SignatureDoesNotMatch"), "{msg}");
    assert!(
        !msg.contains("deadbeef") && !msg.contains("AKIA"),
        "query leaked: {msg}"
    );
}
