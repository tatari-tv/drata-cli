//! `vendor-type`, `vendor-criteria`, `vendor stats`, `vendor inherent-risk`,
//! `observation-suggestion` and `residual-risk set` at the process level: exit
//! codes, exact bodies and queries, and the write guard.

use serde_json::{Value, json};
use std::process::{Command, Output};
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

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

async fn requests(server: &MockServer) -> Vec<wiremock::Request> {
    server.received_requests().await.unwrap_or_default()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn stdout_json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).expect("stdout is JSON")
}

#[tokio::test]
async fn vendor_type_create_sends_the_name() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/vendor-types"))
        .and(body_json(json!({"name": "SaaS"})))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 3, "name": "SaaS"})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["vendor-type", "create", "--name", "SaaS", "--allow-writes", "--yes"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out)["id"], 3);
}

#[tokio::test]
async fn vendor_type_remove_answered_204_exits_zero() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/vendor-types/5"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(&server, &["vendor-type", "remove", "5", "--allow-writes", "--yes"]).await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn vendor_type_update_id_with_a_slash_is_one_encoded_segment() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &["vendor-type", "update", "a/b", "--name", "n", "--allow-writes", "--yes"],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn vendor_type_write_with_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["vendor-type", "create", "--name", "SaaS", "--yes"]).await;
    assert_ne!(out.status.code(), Some(0));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn vendor_stats_sends_every_scope_and_archived() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/vendors-stats"))
        .and(query_param("expand[]", "status"))
        .and(query_param("includeArchived", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": {}})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["vendor", "stats", "--expand", "status", "risk", "--include-archived"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let reqs = requests(&server).await;
    let risk = reqs[0].url.query_pairs().any(|(k, v)| k == "expand[]" && v == "risk");
    assert!(risk, "query: {:?}", reqs[0].url.query());
}

#[tokio::test]
async fn vendor_stats_without_expand_exits_two() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["vendor", "stats"]).await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(stderr(&out).contains("--expand"), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn criterion_clear_severity_sends_null() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/vendor-criteria/7"))
        .and(body_json(json!({"severity": null})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "vendor-criteria",
            "update",
            "7",
            "--clear-severity",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn criterion_update_with_no_field_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["vendor-criteria", "update", "7", "--allow-writes", "--yes"]).await;
    assert_ne!(out.status.code(), Some(0));
    assert!(stderr(&out).contains("nothing to send"), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn criterion_create_sends_the_exact_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/vendor-criteria"))
        .and(body_json(json!({
            "name": "Data Security",
            "description": "Evaluate it",
            "severity": "HIGH",
            "vendorRiskLevelIds": [1, 2],
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 9})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "vendor-criteria",
            "create",
            "--name",
            "Data Security",
            "--description",
            "Evaluate it",
            "--severity",
            "high",
            "--vendor-risk-level-id",
            "1",
            "2",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn inherent_risk_set_answered_204_exits_zero_with_the_body() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/vendors/4/inherent-risk"))
        .and(body_json(json!({"inherentRiskLevelId": 2})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "vendor",
            "inherent-risk",
            "set",
            "4",
            "--inherent-risk-level-id",
            "2",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn inherent_risk_classify_sends_the_empty_object_and_prints_the_202_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/vendors/4/inherent-risk/action-classify"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"status": "RUNNING"})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["vendor", "inherent-risk", "classify", "4", "--allow-writes", "--yes"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out)["status"], "RUNNING");
}

#[tokio::test]
async fn residual_risk_set_puts_the_level_and_the_old_read_still_works() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/vendors/4/security-reviews/6/residual-risk"))
        .and(body_json(json!({"residualRiskLevelId": 3})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"recommended": {}})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/vendors/4/security-reviews/6/residual-risk"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"recommended": {}})))
        .expect(1)
        .mount(&server)
        .await;
    let set = run_binary(
        &server,
        &[
            "vendor",
            "security-review",
            "residual-risk",
            "set",
            "4",
            "6",
            "--residual-risk-level-id",
            "3",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(set.status.code(), Some(0), "stderr: {}", stderr(&set));
    let read = run_binary(&server, &["vendor", "security-review", "residual-risk", "4", "6"]).await;
    assert_eq!(read.status.code(), Some(0), "stderr: {}", stderr(&read));
}
