//! `task` and `framework requirement` at the process level: exact bodies,
//! the legacy and current update paths, the tag filter and exit codes.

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

async fn requests(server: &MockServer) -> usize {
    server.received_requests().await.unwrap_or_default().len()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

#[tokio::test]
async fn task_create_sends_exactly_the_flags() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/tasks"))
        .and(body_json(json!({
            "title": "t", "dueDate": "2026-01-02", "taskType": "GENERAL", "controlIds": [4, 5]
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 9})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "task",
            "create",
            "1",
            "--title",
            "t",
            "--due-date",
            "2026-01-02",
            "--task-type",
            "general",
            "--control-id",
            "4",
            "5",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert!(out.status.success(), "{}", stderr(&out));
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(printed["id"], 9);
}

#[tokio::test]
async fn task_create_without_due_date_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &["task", "create", "1", "--title", "t", "--allow-writes", "--yes"],
    )
    .await;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("--due-date"), "{}", stderr(&out));
    assert_eq!(requests(&server).await, 0);
}

#[tokio::test]
async fn task_update_clear_flags_send_null() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/workspaces/1/tasks/2"))
        .and(body_json(json!({"assigneeId": null, "description": null})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 2})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "task",
            "update",
            "1",
            "2",
            "--clear-assignee-id",
            "--clear-description",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert!(out.status.success(), "{}", stderr(&out));
}

#[tokio::test]
async fn task_run_action_posts_the_action() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/tasks/2/actions"))
        .and(body_json(json!({"action": "complete"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 2})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "task",
            "run-action",
            "1",
            "2",
            "--action",
            "complete",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert!(out.status.success(), "{}", stderr(&out));
}

#[tokio::test]
async fn task_write_on_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &["task", "run-action", "1", "2", "--action", "complete", "--yes"],
    )
    .await;
    assert!(!out.status.success());
    assert_eq!(requests(&server).await, 0);
}

#[tokio::test]
async fn task_upcoming_sends_filters() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/workspaces/1/upcoming-tasks"))
        .and(query_param("status", "PAST_DUE"))
        .and(query_param("sort", "dueDate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["task", "upcoming", "1", "--status", "past_due", "--sort", "dueDate"],
    )
    .await;
    assert!(out.status.success(), "{}", stderr(&out));
}

#[tokio::test]
async fn requirement_list_sends_the_framework_tag() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/workspaces/1/framework-requirements"))
        .and(query_param("frameworkTag", "ISO270172026"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "framework",
            "requirement",
            "list",
            "1",
            "--framework-tag",
            "ISO270172026",
        ],
    )
    .await;
    assert!(out.status.success(), "{}", stderr(&out));
}

#[tokio::test]
async fn requirement_update_and_legacy_hit_their_own_paths() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/workspaces/1/frameworks/2/requirements/3"))
        .and(body_json(json!({"name": "n"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 3})))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/workspaces/1/framework-requirements/3"))
        .and(body_json(json!({"customFields": [{"id": 1, "value": "v"}]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 3})))
        .mount(&server)
        .await;
    let update = run_binary(
        &server,
        &[
            "framework",
            "requirement",
            "update",
            "1",
            "2",
            "3",
            "--name",
            "n",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert!(update.status.success(), "{}", stderr(&update));
    let legacy = run_binary(
        &server,
        &[
            "framework",
            "requirement",
            "update-legacy",
            "1",
            "3",
            "--data",
            r#"{"customFields":[{"id":1,"value":"v"}]}"#,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert!(legacy.status.success(), "{}", stderr(&legacy));
}

#[tokio::test]
async fn requirement_create_posts_one_item_and_refuses_a_missing_name() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/workspaces/1/frameworks/2/requirements"))
        .and(body_json(json!({"data": [{"code": "A.1", "name": "n"}]})))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"data": []})))
        .mount(&server)
        .await;
    let ok = run_binary(
        &server,
        &[
            "framework",
            "requirement",
            "create",
            "1",
            "2",
            "--code",
            "A.1",
            "--name",
            "n",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert!(ok.status.success(), "{}", stderr(&ok));
    let before = requests(&server).await;
    let bad = run_binary(
        &server,
        &[
            "framework",
            "requirement",
            "create",
            "1",
            "2",
            "--code",
            "A.1",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(bad.status.code(), Some(2));
    assert_eq!(requests(&server).await, before);
}
