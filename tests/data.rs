//! `--data` on the wire: the body starts from `--data`, each flag given on the
//! command line overwrites its key, a clap default never does, an explicit
//! `null` survives, and validation and the confirm prompt read the merged body.
//! Also `--count`: one request, and a page without a total is an error.

use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::ConfirmFn;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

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

/// What one dispatch did: its result, the requests sent, the confirm prompts.
struct Run {
    result: eyre::Result<()>,
    requests: Vec<wiremock::Request>,
    prompts: Vec<String>,
}

/// Dispatch `argv` against a mock answering `body`, with a confirm that says
/// yes and records each prompt.
async fn run(argv: &[&str], body: Value) -> Run {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()))
        .unwrap_or_else(|e| panic!("{argv:?} parses: {e}"));
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let seen = prompts.clone();
    let confirm: ConfirmFn = Box::new(move |method: &str, what: &str| {
        seen.lock().expect("prompt lock").push(format!("{method} {what}"));
        Ok(true)
    });
    let result = drata_cli::dispatch(&cli, &client, &config, &confirm).await;
    let requests = server.received_requests().await.unwrap_or_default();
    let prompts = prompts.lock().expect("prompt lock").clone();
    Run {
        result,
        requests,
        prompts,
    }
}

fn sent_body(run: &Run) -> Value {
    assert_eq!(run.requests.len(), 1, "exactly one request");
    serde_json::from_slice(&run.requests[0].body).expect("JSON body")
}

#[tokio::test]
async fn flags_overwrite_data_keys_and_data_fills_the_rest() {
    let run = run(
        &[
            "vendor",
            "update",
            "1",
            "--name",
            "from-flag",
            "--data",
            r#"{"name": "from-data", "notes": "kept"}"#,
        ],
        json!({"id": 1}),
    )
    .await;
    run.result.as_ref().expect("dispatch succeeds");
    assert_eq!(sent_body(&run), json!({"name": "from-flag", "notes": "kept"}));
}

#[tokio::test]
async fn an_explicit_null_in_data_survives() {
    let run = run(
        &["risk", "update", "1", "2", "--data", r#"{"vendorId": null}"#],
        json!({"id": 1}),
    )
    .await;
    run.result.as_ref().expect("dispatch succeeds");
    assert_eq!(sent_body(&run), json!({"vendorId": null}));
}

#[tokio::test]
async fn a_default_never_overwrites_data() {
    // `control create` defaults the two evidence strings to "[]" only when
    // neither a flag nor --data gives them.
    let run = run(
        &[
            "control",
            "create",
            "1",
            "--name",
            "n",
            "--description",
            "d",
            "--code",
            "C-1",
            "--data",
            r#"{"base64Files": "[{\"base64File\": \"x\"}]"}"#,
        ],
        json!({"id": 1}),
    )
    .await;
    run.result.as_ref().expect("dispatch succeeds");
    let body = sent_body(&run);
    assert_eq!(body["base64Files"], json!(r#"[{"base64File": "x"}]"#));
    assert_eq!(body["externalEvidenceMetadata"], json!("[]"));
}

#[tokio::test]
async fn validation_reads_the_merged_body() {
    // A required field from --data satisfies the check; missing from both
    // fails before any request.
    let ok = run(
        &[
            "framework",
            "create",
            "1",
            "--name",
            "n",
            "--data",
            r#"{"shortName": "N", "description": "d"}"#,
        ],
        json!({"id": 1}),
    )
    .await;
    ok.result.as_ref().expect("dispatch succeeds");
    assert_eq!(
        sent_body(&ok),
        json!({"name": "n", "shortName": "N", "description": "d"})
    );
    let missing = run(&["framework", "create", "1", "--name", "n"], json!({"id": 1})).await;
    let err = format!("{:#}", missing.result.expect_err("no shortName"));
    assert!(err.contains("--short-name"), "{err}");
    assert!(missing.requests.is_empty() && missing.prompts.is_empty());
}

#[tokio::test]
async fn a_destructive_action_chosen_through_data_gets_its_preamble() {
    let run = run(
        &["personnel", "group", "replace", "1", "--data", r#"{"groupIds": []}"#],
        json!({"data": []}),
    )
    .await;
    run.result.as_ref().expect("dispatch succeeds");
    assert_eq!(sent_body(&run), json!({"groupIds": []}));
    assert_eq!(run.prompts.len(), 1);
    assert!(run.prompts[0].contains("the scope is cleared"), "{:?}", run.prompts);
}

#[tokio::test]
async fn a_credential_body_still_refuses_inline_data() {
    let run = run(
        &["connection", "aws", "create", "--data", r#"{"name": "n"}"#],
        json!({"id": 1}),
    )
    .await;
    let err = format!("{:#}", run.result.expect_err("inline credential --data is refused"));
    assert!(err.contains("@file"), "{err}");
    assert!(run.requests.is_empty());
}

#[tokio::test]
async fn count_is_one_request_and_a_missing_total_is_an_error() {
    let counted = run(
        &["group", "list", "--count", "--sort", "updatedAt"],
        json!({"data": [{"id": 1}], "pagination": {"cursor": "c", "totalCount": 12}}),
    )
    .await;
    counted.result.as_ref().expect("dispatch succeeds");
    assert_eq!(counted.requests.len(), 1);
    let query: Vec<(String, String)> = counted.requests[0]
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    for want in [("sort", "updatedAt"), ("size", "1"), ("includeTotalCount", "true")] {
        assert!(
            query.contains(&(want.0.to_string(), want.1.to_string())),
            "{want:?} missing from {query:?}"
        );
    }
    let missing = run(
        &["group", "list", "--count"],
        json!({"data": [], "pagination": {"cursor": null}}),
    )
    .await;
    let err = format!("{:#}", missing.result.expect_err("no total"));
    assert!(err.contains("totalCount"), "{err}");
}

#[test]
fn count_conflicts_with_all_and_limit() {
    let parses = |argv: &[&str]| Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied())).is_ok();
    assert!(!parses(&["event", "list", "--count", "--all"]));
    assert!(!parses(&["event", "list", "--count", "--limit", "5"]));
    assert!(!parses(&["vendor", "search", "--count", "--facet", "status"]));
    // Facets come from one page's envelope; --all streams rows only.
    assert!(!parses(&["vendor", "search", "--all", "--facet", "status"]));
    assert!(!parses(&["risk", "search", "--all", "--facet", "STATUS"]));
    assert!(parses(&["workspace", "list", "--all"]));
    assert!(!parses(&["workspace", "list", "--all", "--count"]));
    assert!(parses(&["event", "list", "--count", "--sort", "createdAt"]));
    // Each list offers its op's own sort enum: events sort by createdAt only.
    assert!(!parses(&["event", "list", "--sort", "updatedAt"]));
}
