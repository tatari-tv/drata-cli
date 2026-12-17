//! One test per Appendix B row of `docs/plan/2026-12-13-drata-api-full-conformance.md`,
//! named by row ID. Each fails with its fix reverted.

// The shared command table; this crate reads each row's method, path and argv.
#[allow(dead_code)]
#[path = "commands/table.rs"]
mod table;

#[path = "appendix_b/b1.rs"]
mod b1;
#[path = "appendix_b/b2.rs"]
mod b2;
#[path = "appendix_b/b3.rs"]
mod b3;
#[path = "appendix_b/b4.rs"]
mod b4;

use clap::{CommandFactory, Parser};
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::default_confirm;
use drata_cli::path::PathIdError;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A file every multipart test can send.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/LICENSE");

/// The clap command `path` names (subcommand tokens from the root).
fn command_at(path: &[&str]) -> clap::Command {
    let mut cmd = Cli::command();
    cmd.build();
    let mut current = cmd;
    for token in path {
        current = current
            .find_subcommand(token)
            .unwrap_or_else(|| panic!("no subcommand {token} in {path:?}"))
            .clone();
    }
    current
}

/// The one-paragraph help of the command `path` names.
fn help_about(path: &[&str]) -> String {
    command_at(path)
        .get_about()
        .map(|a| a.to_string())
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// The help text of `--flag` on the command `path` names.
fn long_help_of(path: &[&str], flag: &str) -> String {
    let cmd = command_at(path);
    let arg = cmd
        .get_arguments()
        .find(|a| a.get_long() == Some(flag))
        .unwrap_or_else(|| panic!("no --{flag} on {path:?}"));
    arg.get_long_help()
        .or(arg.get_help())
        .map(|h| h.to_string())
        .unwrap_or_default()
}

/// The rendered `--help` of the command `path` names.
fn help_text(path: &[&str]) -> String {
    command_at(path).render_long_help().to_string()
}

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

/// What one dispatch did.
struct Sent {
    result: eyre::Result<()>,
    requests: Vec<wiremock::Request>,
}

impl Sent {
    /// The one request, after asserting success.
    fn one(self, argv: &[&str]) -> wiremock::Request {
        self.result.unwrap_or_else(|e| panic!("{argv:?}: {e:#}"));
        assert_eq!(self.requests.len(), 1, "{argv:?}: exactly one request");
        self.requests.into_iter().next().expect("one request")
    }

    /// The error, after asserting nothing was sent.
    fn refused(self, argv: &[&str]) -> String {
        assert!(
            self.requests.is_empty(),
            "{argv:?}: sent {} requests",
            self.requests.len()
        );
        format!("{:#}", self.result.expect_err(&format!("{argv:?} must fail")))
    }
}

/// Dispatch `argv` with `--yes` against a server answering `{"id": 1}`.
async fn exchange(argv: &[&str]) -> Sent {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"id": 1, "data": [], "pagination": {"cursor": null}})),
        )
        .mount(&server)
        .await;
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"]))
        .unwrap_or_else(|e| panic!("{argv:?} parses: {e}"));
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let result = drata_cli::dispatch(&cli, &client, &config, &default_confirm(true)).await;
    let requests = server.received_requests().await.unwrap_or_default();
    Sent { result, requests }
}

async fn send_one(argv: &[&str]) -> wiremock::Request {
    exchange(argv).await.one(argv)
}

fn body(req: &wiremock::Request) -> Value {
    serde_json::from_slice(&req.body).unwrap_or_else(|e| panic!("JSON body: {e}"))
}

fn pairs(req: &wiremock::Request) -> Vec<(String, String)> {
    req.url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

/// `req`'s query holds every `(key, value)` in `want`.
fn has_query(req: &wiremock::Request, want: &[(&str, &str)]) {
    let got = pairs(req);
    for (k, v) in want {
        assert!(
            got.iter().any(|(gk, gv)| gk == k && gv == v),
            "`{k}={v}` missing from {:?}",
            req.url.query()
        );
    }
}

/// `argv` (with `--yes`) does not parse.
fn rejected(argv: &[&str]) -> clap::Error {
    Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"]))
        .err()
        .unwrap_or_else(|| panic!("{argv:?} must not parse"))
}

/// The spec's enum values for query param `name` of `GET path`.
fn spec_enum(path: &str, name: &str) -> BTreeSet<String> {
    let spec = Backend::Drata.spec().expect("spec parses");
    let resolve = |mut v: &'static Value| {
        while let Some(r) = v.get("$ref").and_then(Value::as_str) {
            let kind = if r.contains("/parameters/") { "parameters" } else { "schemas" };
            v = spec
                .pointer(&format!("/components/{kind}/{}", r.rsplit('/').next().unwrap_or(r)))
                .unwrap_or_else(|| panic!("dangling {r}"));
        }
        v
    };
    let param = spec["paths"][path]["get"]["parameters"]
        .as_array()
        .unwrap_or_else(|| panic!("no GET {path}"))
        .iter()
        .map(resolve)
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("GET {path} has no {name}"));
    let mut schema = resolve(&param["schema"]);
    if let Some(items) = schema.get("items") {
        schema = resolve(items);
    }
    if let Some(inner) = schema.pointer("/allOf/0") {
        schema = resolve(inner);
    }
    schema["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("GET {path} {name} has no enum"))
        .iter()
        .map(|v| v.as_str().expect("string").to_string())
        .collect()
}

/// The possible values of `--flag` on the command `path` names.
fn offered(path: &[&str], flag: &str) -> BTreeSet<String> {
    command_at(path)
        .get_arguments()
        .find(|a| a.get_long() == Some(flag))
        .unwrap_or_else(|| panic!("no --{flag} on {path:?}"))
        .get_possible_values()
        .iter()
        .map(|v| v.get_name().to_string())
        .collect()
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

/// Follow `$ref` in the embedded Drata spec.
fn resolve(schema: &'static Value) -> &'static Value {
    let spec = Backend::Drata.spec().expect("spec parses");
    let mut s = schema;
    while let Some(r) = s.get("$ref").and_then(Value::as_str) {
        let name = r.rsplit('/').next().unwrap_or(r);
        s = spec
            .pointer(&format!("/components/schemas/{name}"))
            .unwrap_or_else(|| panic!("dangling {r}"));
    }
    s
}

/// Every command-table row whose op is a cursor list (a GET that declares
/// `sort` and answers 200 with `pagination`) and whose first tag is in
/// `tags`, with whether the op also declares `includeTotalCount`.
fn list_rows(tags: &[&str]) -> Vec<(&'static table::Row, bool)> {
    let spec = Backend::Drata.spec().expect("spec parses");
    table::rows()
        .filter(|row| row.method == "GET")
        .filter_map(|row| {
            let op = spec.get("paths")?.get(row.path)?.get("get")?;
            let tag = op.pointer("/tags/0").and_then(Value::as_str)?;
            if !tags.contains(&tag) {
                return None;
            }
            let params: Vec<&str> = op
                .get("parameters")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(resolve)
                .filter(|p| p.get("in").and_then(Value::as_str) == Some("query"))
                .filter_map(|p| p.get("name").and_then(Value::as_str))
                .collect();
            let body = resolve(op.pointer("/responses/200/content/application~1json/schema")?);
            let paged = body.pointer("/properties/pagination").is_some();
            (params.contains(&"sort") && paged).then_some((row, params.contains(&"includeTotalCount")))
        })
        .collect()
}

/// Dispatch `argv` (with `--yes`) on `server`, reset first and answering
/// `body`; the result and the decoded query of each request sent.
async fn run_on(server: &MockServer, argv: &[&str], body: Value) -> (eyre::Result<()>, Vec<Vec<(String, String)>>) {
    server.reset().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"]))
        .unwrap_or_else(|e| panic!("{argv:?} parses: {e}"));
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let result = drata_cli::dispatch(&cli, &client, &config, &default_confirm(cli.yes)).await;
    let queries = server
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| {
            r.url
                .query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect()
        })
        .collect();
    (result, queries)
}

/// Every list in `tags` (`expected` of them) sends `--sort createdAt
/// --sort-dir DESC` as `sort` and `sortDir`, and, where the op declares
/// `includeTotalCount`, `--count` is one request with `size=1` and
/// `includeTotalCount=true`.
async fn lists_sort_and_count(tags: &[&str], expected: usize) {
    let rows = list_rows(tags);
    assert_eq!(rows.len(), expected, "list rows in {tags:?}");
    let server = MockServer::start().await;
    let page = json!({"data": [], "pagination": {"cursor": null}});
    let counted = json!({"data": [{"id": 1}], "pagination": {"cursor": "c", "totalCount": 7}});
    let mut failures = Vec::new();
    for (row, counts) in rows {
        let argv: Vec<&str> = row
            .argv
            .iter()
            .copied()
            .chain(["--sort", "createdAt", "--sort-dir", "DESC"])
            .collect();
        let (result, queries) = run_on(&server, &argv, page.clone()).await;
        let sorted = queries.first().is_some_and(|q| {
            q.contains(&("sort".to_string(), "createdAt".to_string()))
                && q.contains(&("sortDir".to_string(), "DESC".to_string()))
        });
        if result.is_err() || !sorted {
            failures.push(format!("{}: sort not sent ({result:?}, {queries:?})", argv.join(" ")));
        }
        if !counts {
            continue;
        }
        let argv: Vec<&str> = row.argv.iter().copied().chain(["--count"]).collect();
        let (result, queries) = run_on(&server, &argv, counted.clone()).await;
        let one_counted = queries.len() == 1
            && queries[0].contains(&("size".to_string(), "1".to_string()))
            && queries[0].contains(&("includeTotalCount".to_string(), "true".to_string()));
        if result.is_err() || !one_counted {
            failures.push(format!(
                "{}: count not one request ({result:?}, {queries:?})",
                argv.join(" ")
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "lists without sort or count:\n{}",
        failures.join("\n")
    );
}

/// B1-07: the 15 vendor-area lists take `--sort`, `--sort-dir` and `--count`.
#[tokio::test]
async fn b1_07() {
    lists_sort_and_count(
        &[
            "Vendors",
            "Vendor Security Reviews",
            "Vendor Questionnaires",
            "Vendor Criteria",
            "Vendor Risk Levels",
            "Vendor Security Review Assessments",
            "Vendor Security Review Notes",
            "Vendor Security Review Observations",
        ],
        15,
    )
    .await;
}

/// B2-01: the 14 connection, access-review, identity, custom-field, group,
/// workspace and exclusion lists take `--sort` and `--sort-dir`, and `--count`
/// where the op declares `includeTotalCount` (12 of them).
#[tokio::test]
async fn b2_01() {
    lists_sort_and_count(
        &[
            "Groups",
            "Workspaces",
            "Custom Field Definitions",
            "Compliance Check Exclusions",
            "Infrastructure User Identities",
            "Version Control User Identities",
            "Standard Connections",
            "Access Reviews",
        ],
        14,
    )
    .await;
}

/// B3-02: the control, monitoring, framework, audit, register and risk lists
/// (`risk search` included) take `--sort` and `--sort-dir`, and `--count`
/// where the op declares `includeTotalCount`.
#[tokio::test]
async fn b3_02() {
    lists_sort_and_count(
        &[
            "Monitoring Tests",
            "Monitoring Test Tickets",
            "Controls",
            "Control Tickets",
            "Frameworks",
            "Audits",
            "Audit Requests",
            "Risk Registers",
            "Risks",
            "Risk Tickets",
        ],
        26,
    )
    .await;
}

/// B4-28: the personnel, device, policy, evidence, asset, user and event
/// lists take `--sort` and `--sort-dir`, and `--count` where the op declares
/// `includeTotalCount`.
#[tokio::test]
async fn b4_28() {
    lists_sort_and_count(
        &[
            "Personnel",
            "Devices",
            "Policies",
            "Policy Languages",
            "Evidence Library",
            "Evidence",
            "Assets",
            "Users and Roles",
            "Events",
        ],
        20,
    )
    .await;
}
