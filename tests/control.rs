//! `control note | owner | run-action | reset-mappings | workspace-group` at the
//! process level: exit codes, bodies and per-item results.

use serde_json::{Value, json};
use std::process::{Command, Output};
use wiremock::matchers::{body_json, method, path};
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

async fn requests(server: &MockServer) -> usize {
    server.received_requests().await.unwrap_or_default().len()
}

#[tokio::test]
async fn reset_mappings_prints_every_row_and_exits_1_when_one_failed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/controls/action-reset-mappings"))
        .and(body_json(json!({"controlIds": [2, 3]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": [
            {"controlId": 2, "success": true},
            {"controlId": 3, "success": false, "error": "custom controls cannot be reset"}
        ]})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "control",
            "reset-mappings",
            "1",
            "--control-id",
            "2",
            "3",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let printed: Value = serde_json::from_str(&stdout).expect("stdout is JSON");
    assert_eq!(printed["results"].as_array().map(Vec::len), Some(2), "stdout: {stdout}");
    assert!(stdout.contains("custom controls cannot be reset"));
    assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
    assert!(stderr.contains("1 of 2 items failed"), "stderr: {stderr}");
}

#[tokio::test]
async fn reset_mappings_all_succeeded_exits_0() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/controls/action-reset-mappings"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": [
            {"controlId": 2, "success": true}
        ]})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "control",
            "reset-mappings",
            "1",
            "--control-id",
            "2",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[tokio::test]
async fn run_action_mark_out_of_scope_without_rationale_exits_2_naming_it() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "control",
            "run-action",
            "1",
            "2",
            "--action",
            "mark-out-of-scope",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains("--rationale"), "stderr: {stderr}");
    assert_eq!(requests(&server).await, 0);
}

#[tokio::test]
async fn run_action_without_allow_writes_still_exits_2_on_the_missing_rationale() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "control",
            "run-action",
            "1",
            "2",
            "--action",
            "mark-out-of-scope",
            "--yes",
        ],
    )
    .await;
    assert_eq!(
        out.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(requests(&server).await, 0);
}

#[tokio::test]
async fn run_action_sends_the_spec_value_and_a_204_prints_null() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/controls/2/actions"))
        .and(body_json(json!({"action": "markOutOfScope", "rationale": "retired"})))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "control",
            "run-action",
            "1",
            "2",
            "--action",
            "mark-out-of-scope",
            "--rationale",
            "retired",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(requests(&server).await, 1);
}

#[tokio::test]
async fn run_action_mark_in_scope_needs_no_rationale() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/controls/2/actions"))
        .and(body_json(json!({"action": "markInScope"})))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "control",
            "run-action",
            "1",
            "2",
            "--action",
            "markInScope",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[tokio::test]
async fn owner_set_sends_the_whole_list() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/workspaces/1/controls/2/owners"))
        .and(body_json(json!({"ownerUserIds": [3, 4]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ownerIds": [3, 4]})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "control",
            "owner",
            "set",
            "1",
            "2",
            "--owner-user-id",
            "3",
            "4",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(requests(&server).await, 1);
}

#[tokio::test]
async fn note_create_without_a_comment_is_refused_by_clap() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &["control", "note", "create", "1", "2", "--allow-writes", "--yes"],
    )
    .await;
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--comment"));
    assert_eq!(requests(&server).await, 0);
}

#[tokio::test]
async fn note_remove_encodes_the_note_id_and_sends_delete() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/workspaces/1/controls/2/notes/a%2Fb"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["control", "note", "remove", "1", "2", "a/b", "--allow-writes", "--yes"],
    )
    .await;
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(requests(&server).await, 1);
}

#[tokio::test]
async fn a_non_numeric_control_id_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["control", "note", "list", "1", "code:DCF-1"]).await;
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(requests(&server).await, 0);
}

#[tokio::test]
async fn workspace_group_help_ends_in_beta() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["control", "--help"]).await;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.trim_start().starts_with("workspace-group"))
        .expect("listed");
    assert!(line.trim_end().ends_with("(beta)"), "{line}");
}
