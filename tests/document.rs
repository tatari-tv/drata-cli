//! `drata <parent> document ...` at the process level: a 200 with an empty
//! body on a remove exits 0, the two upload sources conflict with exit 2, and
//! the device list is one unpaged response.

use serde_json::{Value, json};
use std::process::{Command, Output};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/LICENSE");

/// Run the built binary with `argv` against `server` through the debug-only
/// `DRATA_TEST_BASE_URL`, a key from the environment and an empty config home.
async fn run_binary(server: &MockServer, argv: &[&str]) -> Output {
    let scratch = tempfile::tempdir().expect("tempdir");
    let uri = server.uri();
    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    tokio::task::spawn_blocking({
        let dir = scratch.path().to_path_buf();
        move || {
            Command::new(env!("CARGO_BIN_EXE_drata"))
                .args(&argv)
                .env("DRATA_TEST_BASE_URL", uri)
                .env("DRATA_API_KEY", "drata-test-key")
                .env_remove("DRATA_PROFILE")
                .env("XDG_CONFIG_HOME", &dir)
                .env("XDG_DATA_HOME", &dir)
                .env("XDG_CACHE_HOME", &dir)
                .env_remove("DRATA_NO_RETRY_429")
                .env_remove("DRATA_REQUESTS_PER_MINUTE")
                .output()
                .expect("run drata")
        }
    })
    .await
    .expect("join")
}

#[tokio::test]
async fn device_document_remove_answered_200_with_no_body_exits_0() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/devices/1/documents/2"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["device", "document", "remove", "1", "2", "--allow-writes", "--yes"],
    )
    .await;
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(server.received_requests().await.unwrap_or_default().len(), 1);
}

#[tokio::test]
async fn remove_on_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["risk", "document", "remove", "1", "2", "3", "--yes"]).await;
    assert_ne!(out.status.code(), Some(0));
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[tokio::test]
async fn upload_with_file_and_file_key_exits_2_naming_both_flags() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "user",
            "document",
            "upload",
            "1",
            "--file",
            FIXTURE,
            "--type",
            "SEC_TRAINING",
            "--file-key",
            "k",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains("--file") && stderr.contains("--file-key"), "{stderr}");
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[tokio::test]
async fn upload_with_file_key_sends_json_type_and_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/users/1/documents"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 9})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "user",
            "document",
            "upload",
            "1",
            "--file-key",
            "k/a.pdf",
            "--type",
            "mfa_evidence",
            "--completion-date",
            "2026-12-01T00:00:00.000Z",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let requests = server.received_requests().await.unwrap_or_default();
    let body: Value = serde_json::from_slice(&requests[0].body).expect("JSON");
    assert_eq!(
        body,
        json!({"type": "MFA_EVIDENCE", "fileKey": "k/a.pdf", "completionDate": "2026-12-01T00:00:00.000Z"})
    );
}

#[tokio::test]
async fn upload_with_no_source_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "user",
            "document",
            "upload",
            "1",
            "--type",
            "SEC_TRAINING",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_ne!(out.status.code(), Some(0));
    assert!(stderr.contains("--file-key"), "{stderr}");
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[tokio::test]
async fn upload_with_file_sends_multipart() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/users/1/documents"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 9})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "user",
            "document",
            "upload",
            "1",
            "--file",
            FIXTURE,
            "--type",
            "SEC_TRAINING",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let requests = server.received_requests().await.unwrap_or_default();
    let content_type = requests[0]
        .headers
        .get("content-type")
        .expect("content-type")
        .to_str()
        .unwrap()
        .to_string();
    assert!(content_type.starts_with("multipart/form-data"), "{content_type}");
    let body = String::from_utf8_lossy(&requests[0].body);
    assert!(
        body.contains("name=\"type\"") && body.contains("SEC_TRAINING"),
        "{body}"
    );
}

#[tokio::test]
async fn device_document_list_prints_the_unpaged_response_whole() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/devices/1/documents"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"documents": [{"id": 5}]})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["device", "document", "list", "1", "--type", "antivirus_evidence"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let printed: Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(printed, json!({"documents": [{"id": 5}]}));
    let requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests[0].url.query(), Some("type=ANTIVIRUS_EVIDENCE"));
}
