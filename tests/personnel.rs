//! `personnel run-action` and `background-check create` at the process level:
//! exact bodies, the `reset-sync-all` preamble, the spec's conditional rules
//! refused before any request, and the irreversible help.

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

async fn requests(server: &MockServer) -> Vec<wiremock::Request> {
    server.received_requests().await.unwrap_or_default()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

async fn answering(at: &str, body: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(at))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"count": 2})))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn reset_sync_sends_the_ids_and_prints_the_count() {
    let server = answering(
        "/personnel/actions",
        json!({"action": "reset-sync", "personnelIds": [4, 5]}),
    )
    .await;
    let out = run_binary(
        &server,
        &[
            "personnel",
            "run-action",
            "--action",
            "reset-sync",
            "--personnel-id",
            "4",
            "5",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let printed: Value = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(printed, json!({"count": 2}));
    assert!(!stderr(&out).contains("account-wide"), "{}", stderr(&out));
}

#[tokio::test]
async fn reset_sync_all_prints_the_account_wide_preamble_under_yes() {
    let server = answering("/personnel/actions", json!({"action": "reset-sync-all"})).await;
    let out = run_binary(
        &server,
        &[
            "personnel",
            "run-action",
            "--action",
            "reset-sync-all",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("every personnel record in the account"), "{err}");
    assert!(err.contains("account-wide"), "{err}");
}

#[tokio::test]
async fn reset_sync_all_through_data_gets_the_preamble_before_the_confirm() {
    let server = answering("/personnel/actions", json!({"action": "reset-sync-all"})).await;
    // No --yes and no TTY: the confirm refuses, after the preamble.
    let out = run_binary(
        &server,
        &[
            "personnel",
            "run-action",
            "--data",
            r#"{"action": "reset-sync-all"}"#,
            "--allow-writes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(err.contains("account-wide"), "{err}");
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn conditional_rules_exit_2_and_send_nothing() {
    let server = MockServer::start().await;
    for argv in [
        &["personnel", "run-action", "--action", "reset-sync"][..],
        &[
            "personnel",
            "run-action",
            "--action",
            "reset-sync-all",
            "--personnel-id",
            "3",
        ][..],
        &["personnel", "run-action", "--action", "reset-everything"][..],
        &["personnel", "run-action"][..],
    ] {
        let mut argv = argv.to_vec();
        argv.extend(["--allow-writes", "--yes"]);
        let out = run_binary(&server, &argv).await;
        assert_eq!(out.status.code(), Some(2), "{argv:?}: {}", stderr(&out));
    }
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn run_action_on_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &["personnel", "run-action", "--action", "reset-sync-all", "--yes"],
    )
    .await;
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("--allow-writes"), "{}", stderr(&out));
    assert!(!stderr(&out).contains("account-wide"), "{}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn background_check_create_sends_the_exact_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/background-checks"))
        .and(body_json(
            json!({"userId": 7, "url": "https://bg.example/7", "filedAt": "2026-12-01"}),
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 3, "user": {"id": 7}})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "background-check",
            "create",
            "--user-id",
            "7",
            "--url",
            "https://bg.example/7",
            "--filed-at",
            "2026-12-01",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn background_check_create_without_filed_at_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "background-check",
            "create",
            "--user-id",
            "7",
            "--url",
            "https://bg.example/7",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(stderr(&out).contains("--filed-at"), "{}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn irreversible_helps_say_so() {
    let server = MockServer::start().await;
    for argv in [
        &["background-check", "create", "--help"][..],
        &["personnel", "run-action", "--help"][..],
    ] {
        let out = run_binary(&server, argv).await;
        let help = String::from_utf8_lossy(&out.stdout);
        assert!(help.contains("Irreversible"), "{argv:?}: {help}");
        assert!(help.contains("irreversible"), "{argv:?}: {help}");
    }
}
