//! Shared machinery for the conformance tests: which rows are in the domain,
//! the clap leaf a row reaches, the flag a spec name maps to, and one
//! dispatch against a shared wiremock server.

use super::renames::{RENAMES, Role};
use super::spec;
use super::table::{Response, Row, rows};
use clap::{CommandFactory, Parser};
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::default_confirm;
use serde_json::{Value, json};
use std::sync::OnceLock;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// The command-table rows whose op's first tag is in `domain`, with the op.
pub fn domain_rows(domain: &[&str]) -> Vec<(&'static Row, &'static Value)> {
    let picked: Vec<_> = rows()
        .map(|row| (row, spec::op(row.method, row.path)))
        .filter(|(_, op)| domain.contains(&spec::first_tag(op)))
        .collect();
    assert!(!picked.is_empty(), "no command-table row is in the conformance domain");
    picked
}

pub fn root_command() -> &'static clap::Command {
    static ROOT: OnceLock<clap::Command> = OnceLock::new();
    ROOT.get_or_init(|| {
        let mut cmd = Cli::command();
        cmd.build();
        cmd
    })
}

/// The clap leaf an argv selects, and how many argv tokens name it.
pub fn leaf(argv: &[&str]) -> (&'static clap::Command, usize) {
    let mut cmd = root_command();
    let mut depth = 0;
    for token in argv {
        match cmd.find_subcommand(token) {
            Some(sub) => {
                cmd = sub;
                depth += 1;
            }
            None => break,
        }
    }
    (cmd, depth)
}

/// The leaf's argument with long name `flag`.
pub fn arg<'a>(cmd: &'a clap::Command, flag: &str) -> Option<&'a clap::Arg> {
    cmd.get_arguments().find(|a| a.get_long() == Some(flag))
}

/// The leaf's possible values for an argument (clap names).
pub fn possible_values(arg: &clap::Arg) -> Vec<String> {
    arg.get_possible_values()
        .iter()
        .filter(|v| !v.is_hide_set())
        .map(|v| v.get_name().to_string())
        .collect()
}

/// True when clap refuses `a` and `b` together, declared on either side.
pub fn conflicts(cmd: &clap::Command, a: &clap::Arg, b: &clap::Arg) -> bool {
    let declared =
        |x: &clap::Arg, y: &clap::Arg| cmd.get_arg_conflicts_with(x).iter().any(|c| c.get_id() == y.get_id());
    declared(a, b) || declared(b, a)
}

/// Sample argv values for the flags of indexed object filters, whose shape
/// (`<id|name>=<value>`) no spec type spells. The request carries the param
/// as indexed keys (`customFields[0][customFieldId]=7`).
pub const OBJECT_SAMPLES: &[(&str, &str)] = &[("custom-field", "7=v1"), ("custom-range-field", "7=1..9")];

/// `fooBar[]` -> `foo-bar`: clap's long-flag naming for a spec name.
pub fn kebab(name: &str) -> String {
    let name = name.trim_end_matches("[]");
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The long flag spec name `name` maps to on `method path`: the op's rename,
/// else the every-op rename, else `kebab(name)`.
pub fn flag_for(method: &str, path: &str, name: &str) -> String {
    renamed(method, path, name, Role::Set).unwrap_or_else(|| kebab(name))
}

/// The long flag that clears nullable body field `name` on `method path`: the
/// op's `Role::Clear` rename, else `clear-<kebab(name)>`.
pub fn clear_flag_for(method: &str, path: &str, name: &str) -> String {
    renamed(method, path, name, Role::Clear).unwrap_or_else(|| format!("clear-{}", kebab(name)))
}

fn renamed(method: &str, path: &str, name: &str, role: Role) -> Option<String> {
    let rows = || RENAMES.iter().filter(|r| r.name == name && r.role == role);
    rows()
        .find(|r| r.op == Some((method, path)))
        .or_else(|| rows().find(|r| r.op.is_none()))
        .map(|r| r.flag.to_string())
}

fn template(response: Response) -> ResponseTemplate {
    match response {
        Response::Page => ResponseTemplate::new(200)
            .set_body_json(json!({"data": [], "pagination": {"cursor": null, "totalCount": 0}})),
        Response::Object => ResponseTemplate::new(200).set_body_json(json!({"id": 1})),
        Response::Empty => ResponseTemplate::new(204),
        Response::Accepted => ResponseTemplate::new(202)
            .set_body_json(json!({"securityReviewId": 2, "workflowId": 1, "action": "start_assessment"})),
        Response::Json(status, body) => {
            ResponseTemplate::new(status).set_body_json(serde_json::from_str::<Value>(body).expect("row body is JSON"))
        }
    }
}

fn config() -> Config {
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

/// What one run did.
pub struct Outcome {
    /// `Err` holds the process exit code the binary would use (clap's for a
    /// parse error) and the message.
    pub result: Result<(), (i32, String)>,
    pub requests: Vec<wiremock::Request>,
}

/// Parse `argv` (with `--yes`) and dispatch it against `server`, reset first
/// and answering `response`. One server serves a whole sweep.
pub async fn run(server: &MockServer, argv: &[&str], response: Response) -> Outcome {
    server.reset().await;
    Mock::given(any()).respond_with(template(response)).mount(server).await;
    let full = std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"]);
    let cli = match Cli::try_parse_from(full) {
        Ok(cli) => cli,
        Err(e) => {
            return Outcome {
                result: Err((e.exit_code(), e.to_string())),
                requests: Vec::new(),
            };
        }
    };
    let config = config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let result = drata_cli::dispatch(&cli, &client, &config, &default_confirm(cli.yes))
        .await
        .map_err(|e| (drata_cli::exit_code(&e), format!("{e:#}")));
    let requests = server.received_requests().await.unwrap_or_default();
    Outcome { result, requests }
}

/// The decoded `(key, value)` query pairs of a request.
pub fn query_pairs(req: &wiremock::Request) -> Vec<(String, String)> {
    req.url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

/// The decoded path segments of a request (after the leading `/`).
pub fn path_segments(req: &wiremock::Request) -> Vec<String> {
    req.url
        .path()
        .trim_start_matches('/')
        .split('/')
        .map(|s| percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned())
        .collect()
}

/// The request's media type, without parameters.
pub fn content_type(req: &wiremock::Request) -> Option<String> {
    req.headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(';').next().unwrap_or("").trim().to_string())
}

/// The part names of a multipart body.
pub fn multipart_names(req: &wiremock::Request) -> Vec<String> {
    let body = String::from_utf8_lossy(&req.body);
    body.match_indices("name=\"")
        .filter(|(i, _)| !body[..*i].ends_with("file"))
        .filter_map(|(i, m)| {
            let rest = &body[i + m.len()..];
            rest.find('"').map(|end| rest[..end].to_string())
        })
        .collect()
}
