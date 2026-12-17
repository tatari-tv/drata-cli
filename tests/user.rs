//! `drata user assigned-policy list | acknowledge` on the wire: the exact
//! acknowledge body, one confirm per batch, per-item results with the process
//! exit code (the built binary against wiremock through the debug-only
//! `DRATA_TEST_BASE_URL`), and the list's `{"data": [...]}` output.

use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::ConfirmFn;
use serde_json::{Value, json};
use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ACCEPTED_AT: &str = "2026-12-01T00:00:00.000Z";

fn test_config() -> Config {
    Config {
        backend: Backend::Drata,
        api_key: "test-key".to_string(),
        region: Some("us".to_string()),
        allow_writes: true,
        profile: "test".to_string(),
        output_format: OutputFormat::Json,
        token_source: TokenSource::CliFlag,
        no_retry_429: false,
        requests_per_minute: drata_cli::client::budget::DEFAULT_REQUESTS_PER_MINUTE,
    }
}

/// A confirm that says yes and counts its calls.
fn counting_confirm(calls: Arc<AtomicUsize>) -> ConfirmFn {
    Box::new(move |_, _| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(true)
    })
}

/// Dispatch `argv` in-process against `server`; the requests it received and
/// how many times it confirmed.
async fn dispatch(server: &MockServer, argv: &[&str]) -> (eyre::Result<()>, Vec<wiremock::Request>, usize) {
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied())).expect("argv parses");
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let calls = Arc::new(AtomicUsize::new(0));
    let result = drata_cli::dispatch(&cli, &client, &config, &counting_confirm(calls.clone())).await;
    let requests = server.received_requests().await.unwrap_or_default();
    (result, requests, calls.load(Ordering::SeqCst))
}

fn body(req: &wiremock::Request) -> Value {
    serde_json::from_slice(&req.body).expect("JSON body")
}

/// Run the built binary with `argv` against `server`, a Drata key from the
/// environment and an empty config home.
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
async fn acknowledge_body_is_accepted_at_and_details() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/users/572/assigned-policies/9/action-acknowledge"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 1, "acceptedAt": ACCEPTED_AT})))
        .mount(&server)
        .await;

    let base = [
        "user",
        "assigned-policy",
        "acknowledge",
        "572",
        "9",
        "--accepted-at",
        ACCEPTED_AT,
    ];
    let with_details: Vec<&str> = base.iter().copied().chain(["--details", "d"]).collect();

    let (result, requests, _) = dispatch(&server, &with_details).await;
    result.expect("acknowledge with --details succeeds");
    assert_eq!(requests.len(), 1);
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).expect("utf8"),
        r#"{"acceptedAt":"2026-12-01T00:00:00.000Z","details":"d"}"#
    );

    server.reset().await;
    Mock::given(method("POST"))
        .and(path("/users/572/assigned-policies/9/action-acknowledge"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 1})))
        .mount(&server)
        .await;
    let (result, requests, _) = dispatch(&server, &base).await;
    result.expect("acknowledge without --details succeeds");
    assert_eq!(requests.len(), 1);
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).expect("utf8"),
        r#"{"acceptedAt":"2026-12-01T00:00:00.000Z"}"#
    );
}

#[tokio::test]
async fn acknowledge_batch_continues_and_exits_1() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/users/572/assigned-policies/9/action-acknowledge"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "name": "ConflictException",
            "statusCode": 409,
            "message": "Policy version already accepted",
            "code": 409
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/users/572/assigned-policies/10/action-acknowledge"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 77, "acceptedAt": ACCEPTED_AT})))
        .expect(1)
        .mount(&server)
        .await;

    let out = run_binary(
        &server,
        &[
            "user",
            "assigned-policy",
            "acknowledge",
            "572",
            "9",
            "10",
            "--accepted-at",
            ACCEPTED_AT,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    let stdout = String::from_utf8(out.stdout).expect("utf8");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "stdout: {stdout}\nstderr: {stderr}");

    let requests = server.received_requests().await.unwrap_or_default();
    let sent: Vec<&str> = requests.iter().map(|r| r.url.path()).collect();
    assert_eq!(
        sent,
        [
            "/users/572/assigned-policies/9/action-acknowledge",
            "/users/572/assigned-policies/10/action-acknowledge",
        ],
        "both POSTs, in order"
    );

    let printed: Value = serde_json::from_str(&stdout).expect("stdout is JSON");
    let rows = printed["data"].as_array().expect("rows under data");
    assert_eq!(rows.len(), 2, "{stdout}");
    assert_eq!(rows[0]["policyId"], json!(9));
    assert_eq!(rows[0]["status"], json!(409));
    assert!(
        rows[0]["error"]
            .as_str()
            .is_some_and(|e| e.contains("Policy version already accepted")),
        "the 409 prints the server's message: {stdout}"
    );
    assert_eq!(rows[1]["policyId"], json!(10));
    assert_eq!(rows[1]["error"], Value::Null);
    assert_eq!(rows[1]["result"]["id"], json!(77));

    assert!(
        stderr.contains(&format!(
            "acknowledging policies 9 10 on behalf of user 572, acceptedAt {ACCEPTED_AT}"
        )),
        "the preamble prints under --yes: {stderr}"
    );
    assert!(stderr.contains("1 of 2 items failed"), "{stderr}");
    eprintln!("observed exit: {:?}\nobserved stdout: {stdout}", out.status.code());
}

#[tokio::test]
async fn acknowledge_confirms_once_for_the_batch() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 1})))
        .mount(&server)
        .await;
    let (result, requests, confirms) = dispatch(
        &server,
        &[
            "user",
            "assigned-policy",
            "acknowledge",
            "email:a@b.test",
            "9",
            "10",
            "11",
            "--accepted-at",
            ACCEPTED_AT,
        ],
    )
    .await;
    result.expect("acknowledge succeeds");
    assert_eq!(confirms, 1);
    assert_eq!(requests.len(), 3);
    assert!(requests.iter().all(|r| body(r) == json!({"acceptedAt": ACCEPTED_AT})));
    assert_eq!(
        requests[0].url.path(),
        "/users/email:a@b.test/assigned-policies/9/action-acknowledge"
    );
}

#[tokio::test]
async fn acknowledge_refused_at_confirm_sends_nothing() {
    let server = MockServer::start().await;
    let cli = Cli::try_parse_from([
        "drata",
        "user",
        "assigned-policy",
        "acknowledge",
        "572",
        "9",
        "--accepted-at",
        ACCEPTED_AT,
    ])
    .expect("argv parses");
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let err = drata_cli::dispatch(&cli, &client, &config, &drata_cli::confirm::always_no())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("aborted"), "{err}");
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[tokio::test]
async fn acknowledge_user_in_another_form_exits_2_before_any_request() {
    let server = MockServer::start().await;
    let (result, requests, confirms) = dispatch(
        &server,
        &[
            "user",
            "assigned-policy",
            "acknowledge",
            "bob@example.com",
            "9",
            "--accepted-at",
            ACCEPTED_AT,
        ],
    )
    .await;
    let err = result.unwrap_err();
    assert_eq!(drata_cli::exit_code(&err), 2, "{err}");
    assert!(requests.is_empty());
    assert_eq!(confirms, 0);
}

#[tokio::test]
async fn list_prints_data_without_pagination() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users/572/assigned-policies"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": 1, "policyId": 9, "acceptedAt": null}],
            "pagination": {"cursor": null}
        })))
        .mount(&server)
        .await;
    let out = run_binary(&server, &["user", "assigned-policy", "list", "572", "--output", "json"]).await;
    let stdout = String::from_utf8(out.stdout).expect("utf8");
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let printed: Value = serde_json::from_str(&stdout).expect("stdout is JSON");
    assert_eq!(printed, json!({"data": [{"id": 1, "policyId": 9, "acceptedAt": null}]}));
}

#[tokio::test]
async fn list_page_without_pagination_fails_closed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users/572/assigned-policies"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": 1}]})))
        .mount(&server)
        .await;
    let (result, _, _) = dispatch(&server, &["user", "assigned-policy", "list", "572"]).await;
    assert!(result.is_err(), "a page with no pagination object must fail");
}
