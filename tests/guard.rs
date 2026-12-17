//! The write guard runs before any prompt: a read-only credential gets
//! `WriteGuardError` for every mutating command, sends no request, and is
//! never asked to confirm a write it cannot make.

// The shared command table; this crate reads only each row's method and argv.
#[allow(dead_code)]
#[path = "commands/table.rs"]
mod table;

use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::{DrataClient, WriteGuardError};
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::ConfirmFn;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn read_only_config() -> Config {
    Config {
        backend: Backend::Drata,
        api_key: "test-key".to_string(),
        region: Some("us".to_string()),
        allow_writes: false,
        profile: "test".to_string(),
        output_format: OutputFormat::Json,
        token_source: TokenSource::CliFlag,
        no_retry_429: false,
        requests_per_minute: drata_cli::client::budget::DEFAULT_REQUESTS_PER_MINUTE,
    }
}

/// A confirm that counts its calls and answers like the real one: yes under
/// `--yes`, the off-TTY refusal without it.
fn counting_confirm(yes: bool, calls: Arc<AtomicUsize>) -> ConfirmFn {
    Box::new(move |method: &str, path: &str| {
        calls.fetch_add(1, Ordering::SeqCst);
        if yes {
            Ok(true)
        } else {
            Err(eyre::eyre!(
                "mutation {method} {path} requires confirmation but stdin/stdout is not a TTY"
            ))
        }
    })
}

/// Dispatch `argv` on a read-only credential against `server`, which answers
/// any request. Returns the error, the requests the server saw and the
/// confirm calls made. The caller resets `server` between runs: one server for
/// the whole sweep, not one per row.
async fn run_read_only(server: &MockServer, argv: &[&str]) -> (eyre::Report, usize, usize) {
    server.reset().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": 1})))
        .mount(server)
        .await;
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()))
        .unwrap_or_else(|e| panic!("{argv:?} parses: {e}"));
    let config = read_only_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), false)
        .expect("client builds")
        .with_base_url(server.uri());
    let calls = Arc::new(AtomicUsize::new(0));
    let confirm = counting_confirm(cli.yes, calls.clone());
    let err = drata_cli::dispatch(&cli, &client, &config, &confirm)
        .await
        .expect_err("a read-only credential cannot write");
    let requests = server.received_requests().await.unwrap_or_default().len();
    (err, requests, calls.load(Ordering::SeqCst))
}

fn is_write_guard(err: &eyre::Report) -> bool {
    err.chain().any(|e| e.is::<WriteGuardError>())
}

#[tokio::test]
async fn read_only_key_never_prompts() {
    // With --yes, and off a TTY without it: the guard fires before the
    // required-flag checks and before the prompt.
    let server = MockServer::start().await;
    for argv in [
        &["policy", "create", "--name", "n", "--yes"][..],
        &["policy", "create", "--name", "n"][..],
    ] {
        let (err, requests, confirms) = run_read_only(&server, argv).await;
        assert!(is_write_guard(&err), "{argv:?}: {err:#}");
        assert_eq!(requests, 0, "{argv:?}: no request");
        assert_eq!(confirms, 0, "{argv:?}: no confirm call");
    }
}

/// Every mutating command-table row, plus `raw`, on a read-only credential:
/// `WriteGuardError`, zero requests, zero confirm calls.
#[tokio::test]
async fn every_mutating_command_is_guarded_before_confirm() {
    let mut argvs: Vec<Vec<&str>> = table::rows()
        .filter(|row| row.method != "GET")
        .map(|row| row.argv.iter().copied().chain(["--yes"]).collect())
        .collect();
    argvs.push(vec!["raw", "POST", "/vendors", "--data", "{}", "--yes"]);
    assert!(argvs.len() > 50, "only {} mutating rows", argvs.len());

    let server = MockServer::start().await;
    let mut failures = Vec::new();
    for argv in &argvs {
        let (err, requests, confirms) = run_read_only(&server, argv).await;
        if !is_write_guard(&err) || requests != 0 || confirms != 0 {
            failures.push(format!(
                "{}: guard={} requests={requests} confirms={confirms}: {err:#}",
                argv.join(" "),
                is_write_guard(&err)
            ));
        }
    }
    assert!(failures.is_empty(), "unguarded writes:\n{}", failures.join("\n"));
}
