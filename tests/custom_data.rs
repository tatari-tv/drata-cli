//! `custom-connection record` and `custom-connection session` at the process
//! level: the per-item rule on both upserts (every response shape), the
//! `session run-action --action complete` preamble and help, exact bodies,
//! paths and query strings, and the confirm.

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

const RECORDS: &str = "/custom-connections/3/resources/7/records";
const SESSION: &str = "/custom-connections/3/resources/7/sessions/up-1";
const ACTIONS: &str = "/custom-connections/3/resources/7/sessions/up-1/actions";

const THREE_RECORDS: &str = r#"{"data": [{"id": "e1"}, {"id": "e2", "name": 5}, {"id": "e3"}]}"#;

/// The two upserts, as (label, path, argv before `--data`).
fn upserts() -> [(&'static str, &'static str, Vec<&'static str>); 2] {
    [
        (
            "record upsert",
            RECORDS,
            vec!["custom-connection", "record", "upsert", "3", "7"],
        ),
        (
            "session upsert",
            SESSION,
            vec!["custom-connection", "session", "upsert", "3", "7", "up-1"],
        ),
    ]
}

/// Run one upsert with `data`, the server answering `status` with `body`.
async fn upsert_answering(at: &str, argv: &[&str], data: &str, status: u16, body: Value) -> (MockServer, Output) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(at))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;
    let mut argv = argv.to_vec();
    argv.extend(["--data", data, "--allow-writes", "--yes"]);
    let out = run_binary(&server, &argv).await;
    (server, out)
}

#[tokio::test]
async fn upsert_200_bulk_array_with_a_400_row_prints_every_row_and_exits_1() {
    let rows = json!([
        {"id": "e1", "statusCode": 201, "data": {"id": "e1"}},
        {"statusCode": 400, "data": {"id": "e2"}, "error": {"error": {"code": 28022, "message": "Schema validation failed"}}},
        {"id": "e3", "statusCode": 200, "data": {"id": "e3"}},
    ]);
    for (label, at, argv) in upserts() {
        let (_server, out) = upsert_answering(at, &argv, THREE_RECORDS, 200, rows.clone()).await;
        assert_eq!(out.status.code(), Some(1), "{label}: stderr: {}", stderr(&out));
        assert_eq!(stdout_json(&out), rows, "{label}");
        assert!(
            stderr(&out).contains("1 of 3 items failed"),
            "{label}: {}",
            stderr(&out)
        );
    }
}

#[tokio::test]
async fn upsert_row_with_an_error_and_no_status_code_exits_1() {
    let rows = json!([{"id": "e1", "statusCode": 200}, {"id": "e2", "error": {"message": "bad"}}]);
    for (label, at, argv) in upserts() {
        let (_server, out) = upsert_answering(at, &argv, THREE_RECORDS, 200, rows.clone()).await;
        assert_eq!(out.status.code(), Some(1), "{label}: stderr: {}", stderr(&out));
        assert!(
            stderr(&out).contains("1 of 2 items failed"),
            "{label}: {}",
            stderr(&out)
        );
    }
}

#[tokio::test]
async fn upsert_200_object_without_id_status_code_or_error_is_unknown_and_exits_1() {
    let unknown = json!({"createdAt": "2020-07-06 12:00:00.000000", "data": {"id": "e1"}});
    for (label, at, argv) in upserts() {
        let (_server, out) = upsert_answering(at, &argv, r#"{"data": {"id": "e1"}}"#, 200, unknown.clone()).await;
        assert_eq!(out.status.code(), Some(1), "{label}: stderr: {}", stderr(&out));
        assert_eq!(stdout_json(&out), unknown, "{label}");
        assert!(
            stderr(&out).contains("1 of 1 items failed"),
            "{label}: {}",
            stderr(&out)
        );
    }
}

#[tokio::test]
async fn upsert_with_every_row_2xx_exits_0() {
    let rows = json!([
        {"id": "e1", "statusCode": 201, "data": {"id": "e1"}},
        {"id": "e2", "statusCode": 200, "data": {"id": "e2"}},
        {"id": "e3", "statusCode": 200, "data": {"id": "e3"}},
    ]);
    for (label, at, argv) in upserts() {
        let (_server, out) = upsert_answering(at, &argv, THREE_RECORDS, 200, rows.clone()).await;
        assert_eq!(out.status.code(), Some(0), "{label}: stderr: {}", stderr(&out));
        assert_eq!(stdout_json(&out), rows, "{label}");
    }
}

#[tokio::test]
async fn upsert_single_object_answer_with_a_2xx_status_code_exits_0() {
    let single = json!({"id": "e1", "statusCode": 201, "data": {"id": "e1"}, "createdAt": "x", "updatedAt": "x"});
    for (label, at, argv) in upserts() {
        let (_server, out) = upsert_answering(at, &argv, r#"{"data": {"id": "e1"}}"#, 201, single.clone()).await;
        assert_eq!(out.status.code(), Some(0), "{label}: stderr: {}", stderr(&out));
        assert_eq!(stdout_json(&out), single, "{label}");
    }
}

#[tokio::test]
async fn upsert_single_object_answer_with_a_400_status_code_exits_1() {
    let single = json!({"statusCode": 400, "data": {"id": "e1"}, "error": {"message": "bad"}});
    for (label, at, argv) in upserts() {
        let (_server, out) = upsert_answering(at, &argv, r#"{"data": {"id": "e1"}}"#, 200, single.clone()).await;
        assert_eq!(out.status.code(), Some(1), "{label}: stderr: {}", stderr(&out));
    }
}

#[tokio::test]
async fn upsert_answered_422_with_an_error_object_reports_the_server_message() {
    let error = json!({"statusCode": 422, "message": "resource schema mismatch", "code": 28022});
    for (label, at, argv) in upserts() {
        let (_server, out) = upsert_answering(at, &argv, r#"{"data": {"id": "e1"}}"#, 422, error.clone()).await;
        assert_eq!(out.status.code(), Some(1), "{label}: stderr: {}", stderr(&out));
        assert!(
            stderr(&out).contains("resource schema mismatch"),
            "{label}: {}",
            stderr(&out)
        );
        assert!(!stderr(&out).contains("items failed"), "{label}: {}", stderr(&out));
    }
}

#[tokio::test]
async fn upsert_sends_data_whole_with_one_confirm_naming_the_count() {
    for (label, at, argv) in upserts() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(at))
            .and(body_json(serde_json::from_str::<Value>(THREE_RECORDS).unwrap()))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([
                {"id": "e1", "statusCode": 200},
                {"id": "e2", "statusCode": 200},
                {"id": "e3", "statusCode": 201}
            ])))
            .expect(1)
            .mount(&server)
            .await;
        let mut args = argv.clone();
        args.extend(["--data", THREE_RECORDS, "--allow-writes", "--yes"]);
        let out = run_binary(&server, &args).await;
        assert_eq!(out.status.code(), Some(0), "{label}: stderr: {}", stderr(&out));

        let mut args = argv.clone();
        args.extend(["--data", THREE_RECORDS, "--allow-writes"]);
        let refused = run_binary(&server, &args).await;
        assert_eq!(refused.status.code(), Some(1), "{label}: stderr: {}", stderr(&refused));
        assert!(
            stderr(&refused).contains("(3 records)"),
            "{label}: {}",
            stderr(&refused)
        );
        assert_eq!(
            requests(&server).await.len(),
            1,
            "{label}: the refused run sent nothing"
        );
    }
}

/// Audit round 3, must-fix 3: the inverse of what
/// `upsert_sends_data_whole_with_one_confirm_naming_the_count` used to pin.
/// Three records sent and one row (or none) back is not success: two records
/// have no outcome, so the command exits 1 naming both counts, after printing
/// what came back.
#[tokio::test]
async fn upsert_answered_with_fewer_rows_than_sent_exits_1_naming_both_counts() {
    for (answer, returned) in [(json!([{"id": "e1", "statusCode": 200}]), 1), (json!([]), 0)] {
        for (label, at, argv) in upserts() {
            let (_server, out) = upsert_answering(at, &argv, THREE_RECORDS, 200, answer.clone()).await;
            assert_eq!(out.status.code(), Some(1), "{label} {answer}: stderr: {}", stderr(&out));
            assert_eq!(stdout_json(&out), answer, "{label}: the rows still print");
            let want = format!("sent 3 items, the response accounts for {returned}");
            assert!(stderr(&out).contains(&want), "{label}: {}", stderr(&out));
        }
    }
}

#[tokio::test]
async fn upsert_data_of_the_wrong_shape_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    for (label, _, argv) in upserts() {
        for data in [
            r#"[{"id": "e1"}]"#,
            r#"{"data": []}"#,
            r#"{"data": "e1"}"#,
            r#"{"records": [{"id": "e1"}]}"#,
        ] {
            let mut args = argv.clone();
            args.extend(["--data", data, "--allow-writes", "--yes"]);
            let out = run_binary(&server, &args).await;
            assert_eq!(out.status.code(), Some(2), "{label} {data}: stderr: {}", stderr(&out));
        }
    }
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn upsert_with_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    for (label, _, argv) in upserts() {
        let mut args = argv.clone();
        args.extend(["--data", THREE_RECORDS, "--yes"]);
        let out = run_binary(&server, &args).await;
        assert_ne!(out.status.code(), Some(0), "{label}");
    }
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn record_upsert_takes_named_connection_and_resource() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/custom-connections/name:HR%20System/resources/name:Employees/records",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "e1", "statusCode": 200})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "record",
            "upsert",
            "name:HR System",
            "name:Employees",
            "--data",
            r#"{"data": {"id": "e1"}}"#,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn session_run_action_help_says_complete_permanently_deletes() {
    let out = Command::new(env!("CARGO_BIN_EXE_drata"))
        .args(["custom-connection", "session", "run-action", "--help"])
        .output()
        .expect("run drata");
    assert_eq!(out.status.code(), Some(0));
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(help.contains("permanently deletes"), "{help}");
    assert!(help.contains("Irreversible"), "{help}");
}

async fn run_action(argv_tail: &[&str], body: Value) -> (MockServer, Output) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(ACTIONS))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sessionId": "up-1", "status": "ACTIVE", "action": "complete", "connectionId": 3, "resourceId": 7
        })))
        .mount(&server)
        .await;
    let mut argv = vec!["custom-connection", "session", "run-action", "3", "7", "up-1"];
    argv.extend(argv_tail);
    let out = run_binary(&server, &argv).await;
    (server, out)
}

#[tokio::test]
async fn session_complete_prints_the_permanent_delete_preamble_under_yes() {
    let (server, out) = run_action(
        &["--action", "complete", "--allow-writes", "--yes"],
        json!({"action": "complete"}),
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("permanently deletes every record"), "{err}");
    assert!(err.contains("session up-1"), "{err}");
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn session_complete_through_data_gets_the_preamble_too() {
    let (_server, out) = run_action(
        &["--data", r#"{"action": "complete"}"#, "--allow-writes", "--yes"],
        json!({"action": "complete"}),
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert!(stderr(&out).contains("permanently deletes"), "{}", stderr(&out));
}

#[tokio::test]
async fn session_cancel_prints_no_preamble() {
    let (_server, out) = run_action(
        &["--action", "cancel", "--allow-writes", "--yes"],
        json!({"action": "cancel"}),
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert!(!stderr(&out).contains("permanently deletes"), "{}", stderr(&out));
}

#[tokio::test]
async fn session_complete_without_yes_off_a_tty_is_refused_after_the_preamble() {
    let (server, out) = run_action(
        &["--action", "complete", "--allow-writes"],
        json!({"action": "complete"}),
    )
    .await;
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("permanently deletes"), "{err}");
    assert!(err.contains("requires confirmation"), "{err}");
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn session_complete_with_a_read_only_key_sends_nothing_and_prints_no_preamble() {
    let (server, out) = run_action(&["--action", "complete", "--yes"], json!({"action": "complete"})).await;
    assert_ne!(out.status.code(), Some(0));
    assert!(!stderr(&out).contains("permanently deletes"), "{}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn record_list_sends_the_session_filter_and_session_list_the_status() {
    let server = MockServer::start().await;
    let page = json!({"data": [], "pagination": {"cursor": null}});
    Mock::given(method("GET"))
        .and(path(RECORDS))
        .and(query_param("sessionId", "up-1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(page.clone()))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/custom-connections/3/resources/7/sessions"))
        .and(query_param("status", "IN_PROGRESS"))
        .respond_with(ResponseTemplate::new(200).set_body_json(page))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["custom-connection", "record", "list", "3", "7", "--session-id", "up-1"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out), json!({"data": []}));
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "session",
            "list",
            "3",
            "7",
            "--status",
            "in_progress",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn record_update_puts_the_body_and_remove_deletes_the_encoded_record() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/custom-connections/3/resources/7/records/emp%2F1"))
        .and(body_json(json!({"data": {"name": "J"}})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "emp/1"})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/custom-connections/3/resources/7/records/emp%2F1"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "record",
            "update",
            "3",
            "7",
            "emp/1",
            "--data",
            r#"{"data": {"name": "J"}}"#,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "record",
            "remove",
            "3",
            "7",
            "emp/1",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}
