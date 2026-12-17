//! `drata control | risk | monitor ticket` and `drata ticketing-connection`
//! on the wire against the live API's ticket ops: link goes to
//! `<parent>/ticket-links`, create to `<parent>/tickets`, a monitoring test's
//! ticket id may be `externalTicketId:<KEY>`, the ticketing option lists drain
//! `nextPage`, and a 503 or 422 prints the server's message.

use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::default_confirm;
use serde_json::{Value, json};
use wiremock::matchers::{any, method, path, query_param, query_param_is_missing};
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

/// Dispatch `argv` (plus `--yes`) against `server`.
async fn run(server: &MockServer, argv: &[&str]) -> eyre::Result<()> {
    let cli = Cli::try_parse_from(
        std::iter::once("drata")
            .chain(argv.iter().copied())
            .chain(std::iter::once("--yes")),
    )
    .expect("argv parses");
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    drata_cli::dispatch(&cli, &client, &config, &default_confirm(cli.yes)).await
}

/// Dispatch `argv` against a mock answering `status` with `body`; return the
/// one request it sent.
async fn sent(argv: &[&str], status: u16, body: Value) -> wiremock::Request {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&server)
        .await;
    run(&server, argv).await.expect("dispatch succeeds");
    let mut requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests.len(), 1, "exactly one request");
    requests.remove(0)
}

fn body(req: &wiremock::Request) -> Value {
    serde_json::from_slice(&req.body).expect("JSON body")
}

#[tokio::test]
async fn risk_ticket_link_posts_the_url_to_ticket_links() {
    let req = sent(
        &["risk", "ticket", "link", "1", "2", "https://t.example/1"],
        201,
        json!({"id": 1}),
    )
    .await;
    assert_eq!(req.method.as_str(), "POST");
    assert_eq!(req.url.path(), "/risk-registers/1/risks/2/ticket-links");
    assert_eq!(body(&req), json!({"ticketUrl": "https://t.example/1"}));
}

#[tokio::test]
async fn control_and_monitor_ticket_link_post_to_ticket_links() {
    let req = sent(
        &["control", "ticket", "link", "1", "2", "https://t.example/1"],
        201,
        json!({"id": 1}),
    )
    .await;
    assert_eq!(req.url.path(), "/workspaces/1/controls/2/ticket-links");
    let req = sent(
        &["monitor", "ticket", "link", "1", "2", "https://t.example/1"],
        201,
        json!({"id": 1}),
    )
    .await;
    assert_eq!(req.url.path(), "/workspaces/1/monitoring-tests/2/ticket-links");
}

#[test]
fn ticket_link_no_longer_takes_a_ticket_url_flag() {
    let err = Cli::try_parse_from([
        "drata",
        "risk",
        "ticket",
        "link",
        "1",
        "2",
        "--ticket-url",
        "https://t.example/1",
    ])
    .unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument, "{err}");
}

#[tokio::test]
async fn ticket_list_encodes_done_filter() {
    let req = sent(
        &["control", "ticket", "list", "1", "2", "--done", "false"],
        200,
        json!({"data": [], "pagination": {"cursor": null}}),
    )
    .await;
    assert_eq!(req.url.path(), "/workspaces/1/controls/2/tickets");
    assert!(req.url.query().unwrap_or_default().contains("isDone=false"));
}

#[tokio::test]
async fn monitor_ticket_create_posts_connection_and_fields_to_tickets() {
    let req = sent(
        &[
            "monitor",
            "ticket",
            "create",
            "1",
            "2",
            "--connection-id",
            "3",
            "--project-id",
            "P",
            "--field",
            "summary",
            "string",
            "Fix it",
            "--field",
            "labels",
            "labels",
            "a",
            "--use-rich-content",
        ],
        201,
        json!({"id": 1}),
    )
    .await;
    assert_eq!(req.method.as_str(), "POST");
    assert_eq!(req.url.path(), "/workspaces/1/monitoring-tests/2/tickets");
    assert_eq!(
        body(&req),
        json!({
            "connectionId": 3,
            "projectId": "P",
            "fields": [
                {"field": "summary", "type": "string", "value": "Fix it"},
                {"field": "labels", "type": "labels", "value": "a"}
            ],
            "useRichContent": true
        })
    );
}

#[tokio::test]
async fn control_ticket_create_posts_to_the_controls_tickets() {
    let req = sent(
        &[
            "control",
            "ticket",
            "create",
            "1",
            "2",
            "--connection-id",
            "3",
            "--issue-type-id",
            "10001",
            "--field",
            "summary",
            "string",
            "s",
        ],
        201,
        json!({"id": 1}),
    )
    .await;
    assert_eq!(req.url.path(), "/workspaces/1/controls/2/tickets");
    assert_eq!(
        body(&req),
        json!({
            "connectionId": 3,
            "issueTypeId": "10001",
            "fields": [{"field": "summary", "type": "string", "value": "s"}]
        })
    );
}

#[tokio::test]
async fn ticket_create_data_is_the_body_and_is_validated() {
    let req = sent(
        &[
            "risk",
            "ticket",
            "create",
            "1",
            "2",
            "--data",
            r#"{"connectionId":9,"fields":[{"field":"summary","type":"string","value":"s"}]}"#,
        ],
        201,
        json!({"id": 1}),
    )
    .await;
    assert_eq!(req.url.path(), "/risk-registers/1/risks/2/tickets");
    assert_eq!(
        body(&req),
        json!({"connectionId": 9, "fields": [{"field": "summary", "type": "string", "value": "s"}]})
    );
    // Validation runs on the merged body: no field is refused before HTTP.
    let server = MockServer::start().await;
    let err = run(
        &server,
        &[
            "risk",
            "ticket",
            "create",
            "1",
            "2",
            "--data",
            r#"{"connectionId":9,"fields":[]}"#,
        ],
    )
    .await
    .unwrap_err();
    assert!(format!("{err:#}").contains("--field"), "{err:#}");
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[test]
fn ticket_create_help_points_at_issue_type_fields() {
    use clap::CommandFactory;
    let mut root = Cli::command();
    for parent in ["control", "risk", "monitor"] {
        let create = root
            .find_subcommand_mut(parent)
            .and_then(|c| c.find_subcommand_mut("ticket"))
            .and_then(|c| c.find_subcommand_mut("create"))
            .unwrap_or_else(|| panic!("{parent} ticket create exists"));
        let help = create.render_long_help().to_string();
        assert!(
            help.contains("ticketing-connection issue-type-fields"),
            "{parent} ticket create --help: {help}"
        );
    }
}

#[tokio::test]
async fn monitor_ticket_get_and_unlink_take_an_external_ticket_id() {
    let req = sent(
        &["monitor", "ticket", "get", "1", "2", "externalTicketId:ENG-42"],
        200,
        json!({"id": 5}),
    )
    .await;
    assert_eq!(req.method.as_str(), "GET");
    assert_eq!(
        req.url.path(),
        "/workspaces/1/monitoring-tests/2/tickets/externalTicketId:ENG-42"
    );
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    run(
        &server,
        &["monitor", "ticket", "unlink", "1", "2", "externalTicketId:ENG-42"],
    )
    .await
    .expect("unlink succeeds");
    let requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "DELETE");
    assert_eq!(
        requests[0].url.path(),
        "/workspaces/1/monitoring-tests/2/tickets/externalTicketId:ENG-42"
    );
}

/// The live spec's `ExceptionResponsePublicV2Dto` shape.
fn exception(status: u16, message: &str) -> Value {
    json!({"name": "Error", "statusCode": status, "message": message, "code": status})
}

#[tokio::test]
async fn ticket_create_503_prints_the_server_message() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(503).set_body_json(exception(503, "Jira is unavailable")))
        .mount(&server)
        .await;
    let err = run(
        &server,
        &[
            "risk",
            "ticket",
            "create",
            "1",
            "2",
            "--connection-id",
            "3",
            "--field",
            "summary",
            "string",
            "s",
        ],
    )
    .await
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("503") && msg.contains("Jira is unavailable"), "{msg}");
}

#[tokio::test]
async fn monitor_ticket_unlink_422_prints_the_server_message() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(422).set_body_json(exception(422, "ticket key matches two tickets")))
        .mount(&server)
        .await;
    let err = run(
        &server,
        &["monitor", "ticket", "unlink", "1", "2", "externalTicketId:ENG-1"],
    )
    .await
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("422") && msg.contains("ticket key matches two tickets"),
        "{msg}"
    );
}

#[tokio::test]
async fn ticketing_connection_projects_follows_two_next_page_pages() {
    let server = MockServer::start().await;
    let projects = "/ticketing-connections/1/projects";
    Mock::given(method("GET"))
        .and(path(projects))
        .and(query_param("size", "500"))
        .and(query_param_is_missing("nextPage"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "1", "name": "A"}], "nextPage": "p2"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(projects))
        .and(query_param("nextPage", "p2"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "2", "name": "B"}], "nextPage": "p3"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(projects))
        .and(query_param("nextPage", "p3"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "3", "name": "C"}], "nextPage": null})),
        )
        .expect(1)
        .mount(&server)
        .await;
    run(&server, &["ticketing-connection", "projects", "1", "--search", "eng"])
        .await
        .expect("projects drains");
    let requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests.len(), 3, "first page plus two nextPage pages");
    for req in &requests {
        assert!(
            req.url.query().unwrap_or_default().contains("search=eng"),
            "{}",
            req.url
        );
    }
}

#[tokio::test]
async fn ticketing_connection_lists_fails_on_a_malformed_page() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/ticketing-connections/1/lists"))
        .and(query_param_is_missing("nextPage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "1"}], "nextPage": "p2"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/ticketing-connections/1/lists"))
        .and(query_param("nextPage", "p2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "nextPage": ""})))
        .mount(&server)
        .await;
    let err = run(&server, &["ticketing-connection", "lists", "1"]).await.unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("/ticketing-connections/1/lists") && msg.contains("page 2"),
        "{msg}"
    );
}

#[tokio::test]
async fn ticketing_connection_issue_type_fields_sends_its_filters() {
    let req = sent(
        &[
            "ticketing-connection",
            "issue-type-fields",
            "1",
            "10001",
            "--project-id",
            "10000",
            "--organization",
            "acme",
        ],
        200,
        json!({"projectId": "10000", "issueTypeId": "10001", "data": []}),
    )
    .await;
    assert_eq!(req.url.path(), "/ticketing-connections/1/issue-types/10001/fields");
    assert_eq!(req.url.query(), Some("projectId=10000&organization=acme"));
}
