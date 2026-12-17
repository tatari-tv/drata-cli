//! `event list --no-connection | --no-user` on the wire: each sends its param
//! blank (`connectionId=` / `userId=`), which the spec reads as "events with
//! no connection / no user", and each conflicts with its id flag.

use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::default_confirm;
use serde_json::json;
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

/// The decoded query pairs of the one request `argv` sends.
async fn query_of(argv: &[&str]) -> Vec<(String, String)> {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .mount(&server)
        .await;
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()))
        .unwrap_or_else(|e| panic!("{argv:?} parses: {e}"));
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    drata_cli::dispatch(&cli, &client, &config, &default_confirm(true))
        .await
        .unwrap_or_else(|e| panic!("{argv:?}: {e:#}"));
    let requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests.len(), 1, "{argv:?}");
    requests[0]
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn blank(key: &str) -> (String, String) {
    (key.to_string(), String::new())
}

#[tokio::test]
async fn no_connection_sends_connection_id_blank() {
    let q = query_of(&["event", "list", "--no-connection"]).await;
    assert!(q.contains(&blank("connectionId")), "{q:?}");
    assert!(!q.iter().any(|(k, _)| k == "userId"), "{q:?}");
    let q = query_of(&["event", "list"]).await;
    assert!(!q.iter().any(|(k, _)| k == "connectionId"), "no flag, no param: {q:?}");
}

#[tokio::test]
async fn no_user_sends_user_id_blank() {
    let q = query_of(&["event", "list", "--no-user"]).await;
    assert!(q.contains(&blank("userId")), "{q:?}");
    assert!(!q.iter().any(|(k, _)| k == "connectionId"), "{q:?}");
}

#[test]
fn blank_flags_conflict_with_their_id_flags() {
    for argv in [
        ["event", "list", "--no-connection", "--connection-id", "3"],
        ["event", "list", "--no-user", "--user-id", "3"],
    ] {
        let err = Cli::try_parse_from(std::iter::once("drata").chain(argv)).expect_err("conflict");
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict, "{argv:?}: {err}");
    }
}
