//! `audit create | personnel | request-owners` and `audit request ...` at the
//! process level: the controls page size, the evaluate-evidence per-request
//! exit rule, exact bodies and exit codes.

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

async fn received(server: &MockServer) -> Vec<wiremock::Request> {
    server.received_requests().await.unwrap_or_default()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn query(req: &wiremock::Request, key: &str) -> Vec<String> {
    req.url
        .query_pairs()
        .filter(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
        .collect()
}

#[tokio::test]
async fn request_controls_pages_at_50() {
    let server = MockServer::start().await;
    let controls = "/workspaces/1/audits/2/requests/3/controls";
    Mock::given(method("GET"))
        .and(path(controls))
        .and(query_param("cursor", "c2"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": 2}], "pagination": {"cursor": null}})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(controls))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": 1}], "pagination": {"cursor": "c2"}})),
        )
        .mount(&server)
        .await;
    let out = run_binary(&server, &["audit", "request", "controls", "1", "2", "3"]).await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let requests = received(&server).await;
    assert_eq!(requests.len(), 2);
    for req in &requests {
        assert_eq!(query(req, "size"), vec!["50"], "{}", req.url);
    }
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(printed, json!({"data": [{"id": 1}, {"id": 2}]}));
}

#[tokio::test]
async fn evaluate_evidence_with_a_failed_and_a_skipped_row_prints_both_and_exits_1() {
    let server = MockServer::start().await;
    let rows = json!({"data": [
        {"requestId": 3, "status": "FAILED", "reason": null, "error": "no evidence"},
        {"requestId": 4, "status": "SKIPPED", "reason": "ALREADY_RUNNING", "error": null}
    ]});
    Mock::given(method("POST"))
        .and(path("/workspaces/1/audits/2/requests/action-evaluate-evidence"))
        .and(body_json(json!({"requestIds": [3, 4]})))
        .respond_with(ResponseTemplate::new(202).set_body_json(rows.clone()))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "audit",
            "request",
            "evaluate-evidence",
            "1",
            "2",
            "--request-id",
            "3",
            "4",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(printed, rows);
    assert!(stderr(&out).contains("1 of 2 items failed"), "{}", stderr(&out));
}

#[tokio::test]
async fn evaluate_evidence_skipped_only_exits_0() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/audits/2/requests/action-evaluate-evidence"))
        .and(body_json(json!({"requestIds": [3], "replaceAcceptedResults": true})))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"data": [
            {"requestId": 3, "status": "SKIPPED", "reason": "ACCEPTED_AS_IS", "error": null}
        ]})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "audit",
            "request",
            "evaluate-evidence",
            "1",
            "2",
            "--request-id",
            "3",
            "--replace-accepted-results",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("SKIPPED"));
}

#[tokio::test]
async fn evaluate_evidence_over_5_requests_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "audit",
            "request",
            "evaluate-evidence",
            "1",
            "2",
            "--request-id",
            "1",
            "2",
            "3",
            "4",
            "5",
            "6",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(received(&server).await.is_empty());
}

#[tokio::test]
async fn unmap_controls_sends_a_delete_with_the_ids() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/workspaces/1/audits/2/requests/3/controls"))
        .and(body_json(json!({"controlIds": [4, 5]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"detached": [4], "skipped": [5]})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "audit",
            "request",
            "unmap-controls",
            "1",
            "2",
            "3",
            "--control-id",
            "4",
            "5",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(printed["skipped"], json!([5]));
}

#[tokio::test]
async fn map_controls_with_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "audit",
            "request",
            "map-controls",
            "1",
            "2",
            "3",
            "--control-id",
            "4",
            "--yes",
        ],
    )
    .await;
    assert_ne!(out.status.code(), Some(0));
    assert!(received(&server).await.is_empty());
}

#[tokio::test]
async fn request_list_and_get_send_evidence_analysis_summary() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/workspaces/1/audits/2/requests"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/workspaces/1/audits/2/requests/3"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 3})))
        .mount(&server)
        .await;
    let list = run_binary(
        &server,
        &[
            "audit",
            "request",
            "list",
            "1",
            "2",
            "--expand",
            "evidenceAnalysisSummary",
        ],
    )
    .await;
    assert_eq!(list.status.code(), Some(0), "{}", stderr(&list));
    let get = run_binary(
        &server,
        &[
            "audit",
            "request",
            "get",
            "1",
            "2",
            "3",
            "--expand",
            "evidenceAnalysisSummary",
        ],
    )
    .await;
    assert_eq!(get.status.code(), Some(0), "{}", stderr(&get));
    let requests = received(&server).await;
    assert_eq!(requests.len(), 2);
    for req in &requests {
        assert_eq!(query(req, "expand[]"), vec!["evidenceAnalysisSummary"], "{}", req.url);
    }
    assert_eq!(query(&requests[0], "size"), vec!["500"]);
}

#[tokio::test]
async fn audit_create_sends_the_flags_and_custom_without_an_id_exits_2() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/audits"))
        .and(body_json(json!({
            "frameworkType": "SOC_2_TYPE_2", "startDate": "2026-01-01", "endDate": "2026-12-31",
            "isInternalAudit": true
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": "a1"})))
        .mount(&server)
        .await;
    let base = [
        "audit",
        "create",
        "1",
        "--start-date",
        "2026-01-01",
        "--end-date",
        "2026-12-31",
        "--allow-writes",
        "--yes",
    ];
    let ok: Vec<&str> = base
        .iter()
        .copied()
        .chain(["--framework-type", "SOC_2_TYPE_2", "--is-internal-audit"])
        .collect();
    let out = run_binary(&server, &ok).await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(received(&server).await.len(), 1);

    let custom: Vec<&str> = base.iter().copied().chain(["--framework-type", "CUSTOM"]).collect();
    let out = run_binary(&server, &custom).await;
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(stderr(&out).contains("--custom-framework-id"), "{}", stderr(&out));
    assert_eq!(received(&server).await.len(), 1, "the CUSTOM run sent nothing");
}

#[tokio::test]
async fn audit_create_help_says_it_cannot_be_undone() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["audit", "create", "--help"]).await;
    assert_eq!(out.status.code(), Some(0));
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(help.contains("cannot be undone"), "{help}");
    assert!(help.contains("creates another audit"), "{help}");
}

#[tokio::test]
async fn personnel_requires_type_and_sends_it() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["audit", "personnel", "1", "2"]).await;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("--type"), "{}", stderr(&out));
    Mock::given(method("GET"))
        .and(path("/workspaces/1/audits/2/personnel"))
        .and(query_param("auditPersonnelType", "FIRED_WITHIN_DATE_RANGE"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["audit", "personnel", "1", "2", "--type", "fired_within_date_range"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
}
