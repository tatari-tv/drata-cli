//! `risk note | library | remove-many | stats | posture | report`, `risk-category`
//! and `risk-settings` at the process level: exit codes, exact bodies, queries
//! and the validate-before-confirm rule of `risk library copy`.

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

#[tokio::test]
async fn library_copy_without_register_id_exits_nonzero_names_it_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "risk",
            "library",
            "copy",
            "--bulk-action-type",
            "COPY_BY_IDS",
            "--risk-id",
            "LIB-1",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(stderr(&out).contains("--register-id"), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn library_copy_missing_register_id_in_data_names_it_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "risk",
            "library",
            "copy",
            "--data",
            r#"{"bulkActionType":"COPY_BY_IDS","riskIds":["LIB-1"],"riskGroups":[]}"#,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(stderr(&out).contains("--register-id"), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

/// Audit round 3, fold 8: a merged copy body with the wrong types exits 2,
/// naming the field, and sends nothing: no confirm, no request.
#[tokio::test]
async fn library_copy_with_mistyped_fields_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    for (data, field) in [
        (
            r#"{"bulkActionType":"COPY_BY_IDS","registerId":"abc","riskIds":["LIB-1"],"riskGroups":[]}"#,
            "registerId",
        ),
        (
            r#"{"bulkActionType":"COPY_BY_IDS","registerId":0,"riskIds":["LIB-1"],"riskGroups":[]}"#,
            "registerId",
        ),
        (
            r#"{"bulkActionType":"COPY_BY_IDS","registerId":1,"riskIds":[false],"riskGroups":[]}"#,
            "riskIds",
        ),
        (
            r#"{"bulkActionType":"COPY_BY_IDS","registerId":1,"riskIds":["LIB-1"],"riskGroups":17}"#,
            "riskGroups",
        ),
        (
            r#"{"bulkActionType":"COPY_BY_GROUPS","registerId":1,"riskIds":[],"riskGroups":["NOPE"]}"#,
            "riskGroups",
        ),
    ] {
        // No --yes: a run that got past validation would hit the refused confirm.
        let out = run_binary(&server, &["risk", "library", "copy", "--data", data, "--allow-writes"]).await;
        assert_eq!(out.status.code(), Some(2), "{data}: stderr: {}", stderr(&out));
        assert!(stderr(&out).contains(field), "{data}: stderr: {}", stderr(&out));
        assert!(!stderr(&out).contains("aborted"), "{data}: reached the confirm");
    }
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn library_copy_by_ids_without_ids_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "risk",
            "library",
            "copy",
            "--bulk-action-type",
            "COPY_BY_IDS",
            "--register-id",
            "1",
            "--risk-group",
            "AI_USE",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(stderr(&out).contains("--risk-id"), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn library_copy_sends_all_four_required_fields() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/risk-library/action-copy"))
        .and(body_json(json!({
            "bulkActionType": "COPY_BY_GROUPS",
            "registerId": 4,
            "riskGroups": ["AI_USE", "PHYSICAL_SITE"],
            "riskIds": []
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"data": []})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "risk",
            "library",
            "copy",
            "--bulk-action-type",
            "copy_by_groups",
            "--register-id",
            "4",
            "--risk-group",
            "AI_USE",
            "PHYSICAL_SITE",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn library_copy_help_says_irreversible() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["risk", "library", "copy", "--help"]).await;
    assert!(String::from_utf8_lossy(&out.stdout).contains("Irreversible"));
}

#[tokio::test]
async fn remove_many_answered_204_exits_0_with_the_exact_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/risk-registers/1/risks/action-delete"))
        .and(body_json(json!({"riskIds": [2, "RISK-003"]})))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "risk",
            "remove-many",
            "1",
            "--risk-id",
            "2",
            "RISK-003",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn remove_many_answered_204_exits_0_with_the_criterion_argv() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/risk-registers/1/risks/action-delete"))
        .and(body_json(json!({"riskIds": [2, 3]})))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "risk",
            "remove-many",
            "1",
            "--risk-id",
            "2",
            "3",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn remove_many_over_300_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    let ids: Vec<String> = (1..=301).map(|n| n.to_string()).collect();
    let mut argv = vec!["risk", "remove-many", "1", "--allow-writes", "--yes", "--risk-id"];
    argv.extend(ids.iter().map(String::as_str));
    let out = run_binary(&server, &argv).await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn remove_many_with_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["risk", "remove-many", "1", "--risk-id", "2", "--yes"]).await;
    assert_ne!(out.status.code(), Some(0));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn category_remove_many_sends_ids_and_exits_0_on_204() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/risk-categories/action-delete"))
        .and(body_json(json!({"ids": [4, 5]})))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "risk-category",
            "remove-many",
            "--id",
            "4",
            "5",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn category_remove_many_without_ids_exits_2() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["risk-category", "remove-many", "--allow-writes", "--yes"]).await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn irreversible_helps_say_so() {
    let server = MockServer::start().await;
    for argv in [
        &["risk", "remove-many", "--help"][..],
        &["risk-category", "remove-many", "--help"][..],
    ] {
        let out = run_binary(&server, argv).await;
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("Irreversible"),
            "{argv:?}"
        );
    }
}

#[tokio::test]
async fn note_create_sends_the_comment_and_update_hits_the_note_path() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/risk-registers/1/risks/RISK-002/notes"))
        .and(body_json(json!({"comment": "hello"})))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 9})))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/risk-registers/1/risks/2/notes/9"))
        .and(body_json(json!({"comment": "again"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 9})))
        .mount(&server)
        .await;
    let create = run_binary(
        &server,
        &[
            "risk",
            "note",
            "create",
            "1",
            "RISK-002",
            "--comment",
            "hello",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(create.status.code(), Some(0), "stderr: {}", stderr(&create));
    let update = run_binary(
        &server,
        &[
            "risk",
            "note",
            "update",
            "1",
            "2",
            "9",
            "--comment",
            "again",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(update.status.code(), Some(0), "stderr: {}", stderr(&update));
}

#[tokio::test]
async fn note_create_without_comment_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &["risk", "note", "create", "1", "2", "--allow-writes", "--yes"],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn note_risk_id_with_a_slash_is_encoded_as_one_segment() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/risk-registers/1/risks/a%2Fb/notes/3"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 3})))
        .mount(&server)
        .await;
    let out = run_binary(&server, &["risk", "note", "get", "1", "a/b", "3"]).await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn posture_sends_months_score_type_and_filters() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/risk-registers/1/risks-posture-over-time"))
        .and(query_param("months", "6"))
        .and(query_param("scoreType", "RESIDUAL"))
        .and(query_param("status[]", "ACTIVE"))
        .and(query_param("ownerIds[]", "7"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": []})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "risk",
            "posture",
            "1",
            "--months",
            "6",
            "--score-type",
            "residual",
            "--status",
            "ACTIVE",
            "--owner-id",
            "7",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let bad = run_binary(&server, &["risk", "posture", "1", "--months", "5"]).await;
    assert_eq!(bad.status.code(), Some(2));
}

#[tokio::test]
async fn report_prints_the_signed_url_json_whole() {
    let server = MockServer::start().await;
    let body = json!({"signedUrl": "https://files.example/r.csv", "fileBuffer": null, "fileName": null});
    Mock::given(method("GET"))
        .and(path("/risk-registers/1/risks-report"))
        .and(query_param("vendorLinked", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&body))
        .mount(&server)
        .await;
    let out = run_binary(&server, &["risk", "report", "1", "--vendor-linked"]).await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let printed: Value = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(printed, body);
}

#[tokio::test]
async fn stats_sends_classifications_and_settings_reads() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/risk-registers/1/risks-stats"))
        .and(query_param("classifications[]", "FINDINGS"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"totalRisks": 3})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/risk-settings"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 1})))
        .mount(&server)
        .await;
    let stats = run_binary(&server, &["risk", "stats", "1", "--classification", "findings"]).await;
    assert_eq!(stats.status.code(), Some(0), "stderr: {}", stderr(&stats));
    let settings = run_binary(&server, &["risk-settings", "get"]).await;
    assert_eq!(settings.status.code(), Some(0), "stderr: {}", stderr(&settings));
}

#[tokio::test]
async fn category_list_sends_source() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/risk-categories"))
        .and(query_param("source", "CUSTOM"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .mount(&server)
        .await;
    let out = run_binary(&server, &["risk-category", "list", "--source", "custom"]).await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}
