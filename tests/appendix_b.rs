//! One test per Appendix B row of `docs/plan/2026-12-13-drata-api-full-conformance.md`,
//! named by row ID. Each fails with its fix reverted.

use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::default_confirm;
use drata_cli::path::PathIdError;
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
    }
}

/// Dispatch `argv` against a mock that answers every request; returns the
/// dispatch result and the paths the server saw, still percent-encoded.
async fn dispatch(argv: &[&str]) -> (eyre::Result<()>, Vec<String>) {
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
    let result = drata_cli::dispatch(&cli, &client, &config, &default_confirm(cli.yes)).await;
    let paths = server
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| r.url.path().to_string())
        .collect();
    (result, paths)
}

/// `argv` sends exactly one request, to exactly `want` (encoded form).
async fn sends(argv: &[&str], want: &str) {
    let (result, paths) = dispatch(argv).await;
    result.unwrap_or_else(|e| panic!("{argv:?}: {e:#}"));
    assert_eq!(paths, vec![want.to_string()], "{argv:?}");
}

/// `argv` is refused before HTTP: a `PathIdError` (exit 2), no request.
async fn refused(argv: &[&str]) {
    let (result, paths) = dispatch(argv).await;
    let err = result.expect_err(&format!("{argv:?} must be refused"));
    assert!(
        err.chain().any(|e| e.is::<PathIdError>()),
        "{argv:?}: not a path id error: {err:#}"
    );
    assert_eq!(drata_cli::exit_code(&err), 2, "{argv:?}");
    assert!(paths.is_empty(), "{argv:?} sent {paths:?}");
}

/// B1-13: vendor ids (and `questionnaireId`, `workspaceId`) are numbers in the
/// spec. A value that is not a positive integer never reaches the wire, so
/// `1?x=y` or `1/documents` cannot rewrite the request.
#[tokio::test]
async fn b1_13() {
    sends(&["vendor", "get", "12"], "/vendors/12").await;
    sends(
        &["vendor", "questionnaire", "get", "12", "3"],
        "/vendors/12/questionnaires/3",
    )
    .await;
    for bad in ["1?x=y", "1/documents", "1#frag", "x", "0"] {
        refused(&["vendor", "get", bad]).await;
        refused(&["vendor", "questionnaire", "get", "1", bad]).await;
        refused(&["vendor-questionnaire-template", "questions", bad]).await;
        refused(&["vendor-criteria-creation", "list", bad]).await;
    }
}

/// B3-01: control, risk and audit path ids are encoded as one
/// segment. String forms the spec accepts (`code:`, `RISK-001`, a string
/// `auditId`) keep their meaning; `/ ? # %` cannot add segments or a query.
#[tokio::test]
async fn b3_01() {
    sends(
        &["control", "get", "1", "code:DCF/37?x#y%z"],
        "/workspaces/1/controls/code:DCF%2F37%3Fx%23y%25z",
    )
    .await;
    sends(
        &["risk", "get", "4", "RISK-001/x?y"],
        "/risk-registers/4/risks/RISK-001%2Fx%3Fy",
    )
    .await;
    sends(&["audit", "get", "1", "a/b?c#d"], "/workspaces/1/audits/a%2Fb%3Fc%23d").await;
    // A numeric position (workspaceId, riskRegisterId, monitor get's testId)
    // refuses a non-number.
    refused(&["monitor", "get", "1", "name:MFA/x?y"]).await;
    refused(&["control", "get", "x", "1"]).await;
    refused(&["risk", "get", "1/2", "RISK-001"]).await;
}

/// B4-35: device, asset, policy, personnel, user, role, event and evidence
/// library ids. `email:` and `role:` forms and the string `eventId` are
/// encoded as one segment; numeric positions refuse anything else, zero
/// included (the live spec's `minimum: 1` on evidence ids).
#[tokio::test]
async fn b4_35() {
    sends(&["user", "get", "email:a/b@c.d"], "/users/email:a%2Fb@c.d").await;
    sends(&["user", "role", "role:A/B?x"], "/roles/role:A%2FB%3Fx").await;
    sends(&["personnel", "get", "email:x#y@c.d"], "/personnel/email:x%23y@c.d").await;
    sends(&["event", "get", "e/1?x#y"], "/events/e%2F1%3Fx%23y").await;
    sends(&["evidence", "get", "1", "2"], "/workspaces/1/evidence-library/2").await;
    for bad in ["1/x", "1?x=y", "x", "0"] {
        refused(&["device", "get", bad]).await;
        refused(&["asset", "get", bad]).await;
        refused(&["policy", "get", bad]).await;
        refused(&["evidence", "get", "1", bad]).await;
    }
}
