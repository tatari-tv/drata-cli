//! Spec-driven conformance: every command-table row in the domain is checked
//! against its op in the embedded spec, so a flag, body key, enum, example,
//! label or page size that drifts from the spec fails here, not in review.
//!
//! What the spec cannot judge (help prose, conditional requirements, response
//! extraction) is owned by `tests/appendix_b.rs`, one test per finding.

// The shared command table; this crate reads every field of each row.
#[allow(dead_code)]
#[path = "commands/table.rs"]
mod table;

#[path = "conformance/harness.rs"]
mod harness;
#[path = "conformance/renames.rs"]
mod renames;
#[path = "conformance/spec.rs"]
mod spec;

use harness::{
    OBJECT_SAMPLES, arg, clear_flag_for, conflicts, content_type, domain_rows, flag_for, leaf, multipart_names,
    path_segments, possible_values, query_pairs, run,
};
use serde_json::Value;
use std::collections::BTreeSet;
use wiremock::MockServer;

/// The spec tags these tests cover: every tag with no open Appendix B row
/// after Phases 1-2 of `docs/plan/2026-12-13-drata-api-full-conformance.md`.
/// Phases 3-6 add their areas' tags; Phase 6 deletes this list and the tests
/// run over every row.
const CONFORMANCE_DOMAIN: &[&str] = &[
    "Assets",
    "Audit Requests",
    "Audits",
    "Background Checks",
    "Company",
    "Compliance Check Exclusions",
    "Control Notes",
    "Control Owners",
    "Control Tickets",
    "Controls",
    "Custom Connections",
    "Custom Data Records",
    "Device Documents",
    "Devices",
    "Events",
    "Evidence",
    "Evidence Library",
    "Frameworks",
    "Groups",
    "HRIS User Identities",
    "Monitoring Test Tickets",
    "Monitoring Tests",
    "Personnel",
    "Policies",
    "Policy Languages",
    "Procurement Connection Mappings",
    "Risk Documents",
    "Risk Library",
    "Risk Notes",
    "Risk Registers",
    "Risk Tickets",
    "Risks",
    "Standard Connections",
    "Tasks",
    "Ticketing Connections",
    "Uploads",
    "User Documents",
    "User's Assigned Policies",
    "Users and Roles",
    "Vendor Agent Reviews",
    "Vendor Criteria",
    "Vendor Documents",
    "Vendor Questionnaires",
    "Vendor Risk Levels",
    "Vendor Security Review Assessments",
    "Vendor Security Review Notes",
    "Vendor Security Review Observations",
    "Vendor Security Reviews",
    "Vendor Types",
    "Vendors",
];

/// Query params no flag carries: the drain functions own them.
const DRAIN_OWNED: &[&str] = &["cursor", "nextPage", "size"];

fn fail(failures: Vec<String>, what: &str) {
    assert!(failures.is_empty(), "{what}:\n{}", failures.join("\n"));
}

fn label(row: &table::Row) -> String {
    format!("{} {} (`{}`)", row.method, row.path, row.argv.join(" "))
}

/// The argv values and the expected wire value for one flag: no value for a
/// switch (`true` on the wire), the first possible value for an enum, else a
/// sample of the spec type. `Err` for a shape with no scalar sample.
fn sample(arg: &clap::Arg, schema: &'static Value) -> Result<(Vec<String>, String), String> {
    if !arg.get_action().takes_values() {
        return Ok((Vec::new(), "true".to_string()));
    }
    if let Some(first) = possible_values(arg).into_iter().next() {
        return Ok((vec![first.clone()], first));
    }
    let schema = spec::resolve(schema);
    let scalar = if schema.get("type").and_then(Value::as_str) == Some("array") {
        spec::resolve(schema.get("items").unwrap_or(&Value::Null))
    } else {
        schema
    };
    let value = match (
        scalar.get("type").and_then(Value::as_str),
        scalar.get("format").and_then(Value::as_str),
    ) {
        (Some("boolean"), _) => "true",
        (Some("number" | "integer"), _) => "7",
        (Some("string"), Some("date-time")) => "2026-01-02T03:04:05.000Z",
        (Some("string"), Some("date")) => "2026-01-02",
        (Some("string"), Some("email")) => "a@b.test",
        (Some("string") | None, _) if scalar.get("properties").is_none() => "v1",
        _ => return Err("an object-valued param has no scalar sample".to_string()),
    };
    Ok((vec![value.to_string()], value.to_string()))
}

/// What a run must find in the query for one param.
enum Expect {
    /// `key=value`.
    Pair(String, String),
    /// `key` with any value (the row's argv already sets it).
    Key(String),
    /// Some `key[...]` (an indexed object filter).
    Indexed(String),
}

impl Expect {
    fn found(&self, pairs: &[(String, String)]) -> bool {
        match self {
            Expect::Pair(k, v) => pairs.iter().any(|(pk, pv)| pk == k && pv == v),
            Expect::Key(k) => pairs.iter().any(|(pk, _)| pk == k),
            Expect::Indexed(k) => pairs.iter().any(|(pk, _)| pk.starts_with(&format!("{k}["))),
        }
    }
}

/// One run's argv additions and what its request must carry.
#[derive(Default)]
struct Run {
    args: Vec<&'static clap::Arg>,
    argv: Vec<String>,
    expect: Vec<Expect>,
}

/// Test 1: Per op, argvs setting every query param flag send each `key=value`.
/// Flags clap refuses together go in separate runs.
#[tokio::test]
async fn every_query_param_is_sent() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        let params = spec::query_params(op);
        let wanted: Vec<_> = params
            .iter()
            .filter(|(n, _)| !DRAIN_OWNED.contains(&n.as_str()))
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let (cmd, _) = leaf(row.argv);
        let mut runs: Vec<Run> = vec![Run::default()];
        for (name, param) in &wanted {
            let flag = flag_for(row.method, row.path, name);
            let Some(a) = arg(cmd, &flag) else {
                failures.push(format!("{}: param `{name}` has no flag --{flag}", label(row)));
                continue;
            };
            let (values, expect) = if row.argv.contains(&format!("--{flag}").as_str()) {
                (None, Expect::Key((*name).clone()))
            } else if let Some((_, value)) = OBJECT_SAMPLES.iter().find(|(f, _)| *f == flag) {
                (Some(vec![value.to_string()]), Expect::Indexed((*name).clone()))
            } else {
                match sample(a, spec::param_schema(param)) {
                    Ok((values, wire)) => (Some(values), Expect::Pair((*name).clone(), wire)),
                    Err(why) => {
                        failures.push(format!("{}: param `{name}`: {why}", label(row)));
                        continue;
                    }
                }
            };
            let at = match runs.iter().position(|r| !r.args.iter().any(|b| conflicts(cmd, a, b))) {
                Some(at) => at,
                None => {
                    runs.push(Run::default());
                    runs.len() - 1
                }
            };
            let run_for = &mut runs[at];
            if let Some(values) = values {
                run_for.argv.push(format!("--{flag}"));
                run_for.argv.extend(values);
            }
            run_for.args.push(a);
            run_for.expect.push(expect);
        }
        for planned in runs {
            let argv: Vec<String> = row.argv.iter().map(|s| s.to_string()).chain(planned.argv).collect();
            let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
            let outcome = run(&server, &refs, row.response).await;
            if let Err((code, msg)) = &outcome.result {
                failures.push(format!("{}: `{}` failed ({code}): {msg}", label(row), argv.join(" ")));
                continue;
            }
            let Some(req) = outcome.requests.first() else {
                failures.push(format!("{}: `{}` sent nothing", label(row), argv.join(" ")));
                continue;
            };
            let pairs = query_pairs(req);
            for expect in planned.expect {
                if !expect.found(&pairs) {
                    let what = match &expect {
                        Expect::Pair(k, v) => format!("{k}={v}"),
                        Expect::Key(k) => k.clone(),
                        Expect::Indexed(k) => format!("{k}[...]"),
                    };
                    failures.push(format!("{}: `{what}` missing from {:?}", label(row), req.url.query()));
                }
            }
        }
    }
    fail(failures, "query params not sent");
}

/// Test 2: Every JSON-body op's command takes `--data`.
#[test]
fn every_json_body_op_accepts_data() {
    let failures: Vec<String> = domain_rows(CONFORMANCE_DOMAIN)
        .into_iter()
        .filter(|(_, op)| spec::body_content_types(op).iter().any(|c| c == "application/json"))
        .filter(|(row, _)| arg(leaf(row.argv).0, "data").is_none())
        .map(|(row, _)| format!("{}: no --data", label(row)))
        .collect();
    fail(failures, "JSON-body commands without --data");
}

/// Test 3: Every row's request body carries only keys of the op's body schema.
#[tokio::test]
async fn sent_body_keys_are_in_schema() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        if spec::body_content_types(op).is_empty() {
            continue;
        }
        let outcome = run(&server, row.argv, row.response).await;
        let Some(req) = outcome.requests.first() else {
            failures.push(format!("{}: sent nothing: {:?}", label(row), outcome.result));
            continue;
        };
        let Some(ct) = content_type(req) else {
            continue;
        };
        let keys: Vec<String> = match ct.as_str() {
            "application/json" => match serde_json::from_slice::<Value>(&req.body) {
                Ok(Value::Object(m)) => m.keys().cloned().collect(),
                Ok(Value::Array(items)) => items
                    .iter()
                    .filter_map(Value::as_object)
                    .flat_map(|m| m.keys().cloned())
                    .collect(),
                Ok(_) => Vec::new(),
                Err(e) => {
                    failures.push(format!("{}: body is not JSON: {e}", label(row)));
                    continue;
                }
            },
            "multipart/form-data" => multipart_names(req),
            _ => Vec::new(),
        };
        let schema = spec::body_schema(op, &ct).or_else(|| spec::body_schema(op, "application/json"));
        let Some(schema) = schema else {
            failures.push(format!("{}: sent {ct}, the op has no schema for it", label(row)));
            continue;
        };
        let (props, _) = spec::properties(spec::object_schema(schema));
        for key in keys {
            if !props.contains_key(&key) {
                failures.push(format!("{}: sent key `{key}` not in the body schema", label(row)));
            }
        }
    }
    fail(failures, "body keys outside the schema");
}

/// Test 4: The request content type is one the op lists. Multipart is allowed for
/// a JSON body that carries a `format: binary` property (the spec contradicts
/// itself there): a rule on the schema's shape, not an op exemption.
#[tokio::test]
async fn content_type_matches_spec() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        let listed = spec::body_content_types(op);
        if listed.is_empty() {
            continue;
        }
        let outcome = run(&server, row.argv, row.response).await;
        let Some(ct) = outcome.requests.first().and_then(content_type) else {
            continue;
        };
        let binary_json = ct == "multipart/form-data"
            && spec::body_schema(op, "application/json").is_some_and(spec::has_binary_property);
        if !listed.contains(&ct) && !binary_json {
            failures.push(format!("{}: sent {ct}, spec lists {listed:?}", label(row)));
        }
    }
    fail(failures, "content types the spec does not list");
}

/// The argv index of the token that filled each path position of a row, from
/// a baseline run. `Err` when a value is absent from the argv or ambiguous.
async fn id_positions(server: &MockServer, row: &table::Row, names: &[String]) -> Result<Vec<usize>, String> {
    let outcome = run(server, row.argv, row.response).await;
    let req = outcome
        .requests
        .first()
        .ok_or_else(|| format!("baseline sent nothing: {:?}", outcome.result))?;
    let template: Vec<&str> = row.path.trim_start_matches('/').split('/').collect();
    let sent = path_segments(req);
    let (_, depth) = leaf(row.argv);
    let mut out = Vec::new();
    for name in names {
        let at = template
            .iter()
            .position(|s| *s == format!("{{{name}}}"))
            .ok_or_else(|| format!("no `{{{name}}}` in the template"))?;
        let value = sent.get(at).ok_or_else(|| "baseline path is short".to_string())?;
        let hits: Vec<usize> = (depth..row.argv.len()).filter(|i| row.argv[*i] == value).collect();
        match hits.as_slice() {
            [one] => out.push(*one),
            [] => return Err(format!("`{name}` = `{value}` is not an argv token")),
            _ => return Err(format!("`{name}` = `{value}` appears {} times in the argv", hits.len())),
        }
    }
    Ok(out)
}

/// Test 5: Distinct ids holding `/ ? # %` per string position arrive encoded, one
/// segment each. Numeric positions given `x` or `0` send nothing, exit 2.
#[tokio::test]
async fn every_path_id_is_encoded() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    for (row, _) in domain_rows(CONFORMANCE_DOMAIN) {
        let names = spec::placeholders(row.path);
        if names.is_empty() {
            continue;
        }
        let positions = match id_positions(&server, row, &names).await {
            Ok(p) => p,
            Err(why) => {
                failures.push(format!("{}: {why}", label(row)));
                continue;
            }
        };
        let numeric: Vec<bool> = names.iter().map(|n| spec::numeric_position(row.path, n)).collect();

        let strings: Vec<(usize, usize)> = positions
            .iter()
            .zip(&numeric)
            .enumerate()
            .filter(|(_, (_, is_number))| !**is_number)
            .map(|(i, (at, _))| (i, *at))
            .collect();
        if !strings.is_empty() {
            // With `%`: sent as one segment, or refused as a usage error (a
            // position whose accepted forms hold no `%`). Without it: sent.
            let mut sent = false;
            for with_percent in [true, false] {
                let mut argv: Vec<String> = row.argv.iter().map(|s| s.to_string()).collect();
                let mut want = Vec::new();
                for &(i, at) in &strings {
                    let tail = if with_percent { "%d" } else { "" };
                    let id = format!("{}s{i}/a?b#c{tail}", spec::string_prefix(row.path, &names[i]));
                    argv[at] = id.clone();
                    want.push((names[i].clone(), id));
                }
                let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
                let outcome = run(&server, &refs, row.response).await;
                match (&outcome.result, outcome.requests.first()) {
                    (Ok(()), Some(req)) => {
                        let template: Vec<&str> = row.path.trim_start_matches('/').split('/').collect();
                        let segments = path_segments(req);
                        if segments.len() != template.len() {
                            failures.push(format!("{}: sent {} for {:?}", label(row), req.url.path(), want));
                        }
                        for (name, id) in &want {
                            let at = template.iter().position(|s| *s == format!("{{{name}}}"));
                            if at.and_then(|a| segments.get(a)) != Some(id) {
                                failures.push(format!("{}: `{name}` = {id:?} sent as {}", label(row), req.url.path()));
                            }
                        }
                        sent = true;
                        break;
                    }
                    (Err((2, _)), None) if with_percent => continue,
                    (result, _) => {
                        failures.push(format!("{}: string ids {want:?}: {result:?}", label(row)));
                        sent = true;
                        break;
                    }
                }
            }
            if !sent {
                failures.push(format!("{}: string ids refused even without `%`", label(row)));
            }
        }

        for (i, (&at, &is_number)) in positions.iter().zip(&numeric).enumerate() {
            if !is_number {
                continue;
            }
            for bad in ["x", "0"] {
                let mut argv: Vec<&str> = row.argv.to_vec();
                argv[at] = bad;
                let outcome = run(&server, &argv, row.response).await;
                let exit = outcome.result.as_ref().err().map(|(code, _)| *code);
                if exit != Some(2) || !outcome.requests.is_empty() {
                    failures.push(format!(
                        "{}: `{}` = {bad:?}: exit {exit:?}, {} requests",
                        label(row),
                        names[i],
                        outcome.requests.len()
                    ));
                }
            }
        }
    }
    fail(failures, "path ids not encoded or not refused");
}

/// Every enum on a query param or body field of `op`, by spec name.
fn enums(op: &'static Value) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = spec::query_params(op)
        .into_iter()
        .map(|(name, p)| (name, spec::enum_values(spec::param_schema(p))))
        .collect();
    for ct in spec::body_content_types(op) {
        if let Some(schema) = spec::body_schema(op, &ct) {
            let (props, _) = spec::properties(spec::object_schema(schema));
            out.extend(props.into_iter().map(|(name, p)| (name, spec::enum_values(p))));
        }
    }
    out.retain(|(_, values)| !values.is_empty());
    out
}

/// Test 6: Every enum param or body field that has a flag offers exactly the spec
/// values. A free-string flag for an enum fails. One command can serve two ops
/// whose enums differ (`risk search` with and without `--register-id`): a value
/// the flag offers beyond this op's is allowed only when this row's argv with
/// that value is refused before any request.
#[tokio::test]
async fn enum_flags_match_spec() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        let (cmd, _) = leaf(row.argv);
        for (name, values) in enums(op) {
            let flag = flag_for(row.method, row.path, &name);
            let Some(a) = arg(cmd, &flag) else {
                continue;
            };
            let offered: BTreeSet<String> = possible_values(a).into_iter().collect();
            let spec_values: BTreeSet<String> = values.into_iter().collect();
            let missing: Vec<&String> = spec_values.difference(&offered).collect();
            if !missing.is_empty() || offered.is_empty() {
                failures.push(format!(
                    "{}: --{flag} offers {offered:?}, spec `{name}` is {spec_values:?}",
                    label(row)
                ));
                continue;
            }
            for extra in offered.difference(&spec_values) {
                let flag_arg = format!("--{flag}");
                let argv: Vec<&str> = row
                    .argv
                    .iter()
                    .copied()
                    .chain([flag_arg.as_str(), extra.as_str()])
                    .collect();
                let outcome = run(&server, &argv, row.response).await;
                if outcome.result.is_ok() || !outcome.requests.is_empty() {
                    failures.push(format!(
                        "{}: --{flag} offers `{extra}`, not in spec `{name}`, and `{}` is not refused before HTTP",
                        label(row),
                        argv.join(" ")
                    ));
                }
            }
        }
    }
    fail(failures, "enum flags that differ from the spec");
}

/// Test 7: Every `--example` prints only schema keys and every required key.
#[test]
fn examples_are_valid() {
    use clap::Parser;
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        let (cmd, depth) = leaf(row.argv);
        if arg(cmd, "example").is_none() {
            continue;
        }
        let argv = std::iter::once("drata")
            .chain(row.argv[..depth].iter().copied())
            .chain(["--example"]);
        let cli = match drata_cli::cli::Cli::try_parse_from(argv) {
            Ok(cli) => cli,
            Err(e) => {
                failures.push(format!("{}: `--example` alone does not parse: {e}", label(row)));
                continue;
            }
        };
        let text = match drata_cli::example_if_requested(&cli) {
            Some(Ok(text)) => text,
            Some(Err(e)) => {
                failures.push(format!("{}: --example failed: {e:#}", label(row)));
                continue;
            }
            None => {
                failures.push(format!("{}: --example prints nothing", label(row)));
                continue;
            }
        };
        let value: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                failures.push(format!("{}: --example is not JSON: {e}", label(row)));
                continue;
            }
        };
        let Some(schema) = spec::body_schema(op, "application/json") else {
            failures.push(format!("{}: --example on an op with no JSON body", label(row)));
            continue;
        };
        let object = match &value {
            Value::Array(items) => items.first().cloned().unwrap_or_default(),
            other => other.clone(),
        };
        let Some(object) = object.as_object() else {
            failures.push(format!("{}: --example is not an object", label(row)));
            continue;
        };
        let (props, required) = spec::properties(spec::object_schema(schema));
        for key in object.keys() {
            if !props.contains_key(key) {
                failures.push(format!("{}: --example key `{key}` not in the schema", label(row)));
            }
        }
        for key in required {
            if !object.contains_key(&key) {
                failures.push(format!("{}: --example lacks required `{key}`", label(row)));
            }
        }
    }
    fail(failures, "invalid --example output");
}

/// Test 8: Every nullable body field that has a flag has `--clear-<field>`.
#[test]
fn nullable_fields_can_be_cleared() {
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        let (cmd, _) = leaf(row.argv);
        let Some(schema) = spec::body_schema(op, "application/json") else {
            continue;
        };
        let (props, _) = spec::properties(spec::object_schema(schema));
        for (name, prop) in props {
            let flag = flag_for(row.method, row.path, &name);
            if !spec::nullable(prop) || arg(cmd, &flag).is_none() {
                continue;
            }
            let clear = clear_flag_for(row.method, row.path, &name);
            if arg(cmd, &clear).is_none() {
                failures.push(format!(
                    "{}: nullable `{name}` has --{flag} but no --{clear}",
                    label(row)
                ));
            }
        }
    }
    fail(failures, "nullable fields that cannot be cleared");
}

/// Test 9: Beta ops' help ends `(beta)`; superseded ops' help ends
/// `(superseded by <op>)`; no other help carries either label.
#[test]
fn help_labels_match_spec() {
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        let (cmd, _) = leaf(row.argv);
        let about = cmd.get_about().map(|a| a.to_string()).unwrap_or_default();
        let about = about.trim();
        let beta = about.ends_with("(beta)");
        let superseded = about.contains("(superseded by ") && about.ends_with(')');
        if beta != spec::is_beta(op) {
            failures.push(format!(
                "{}: spec beta {}, help {about:?}",
                label(row),
                spec::is_beta(op)
            ));
        }
        if superseded != spec::is_superseded(op) {
            failures.push(format!(
                "{}: spec superseded {}, help {about:?}",
                label(row),
                spec::is_superseded(op)
            ));
        }
    }
    fail(failures, "help labels that differ from the spec");
}

/// Test 10: Every list row asks for a page no larger than the op's `size` maximum.
#[tokio::test]
async fn list_page_size_within_spec() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    for (row, op) in domain_rows(CONFORMANCE_DOMAIN) {
        let Some(size) = spec::query_params(op).get("size").copied() else {
            continue;
        };
        let Some(max) = spec::param_schema(size).get("maximum").and_then(Value::as_f64) else {
            continue;
        };
        let outcome = run(&server, row.argv, row.response).await;
        for req in &outcome.requests {
            for (k, v) in query_pairs(req) {
                if k == "size" && v.parse::<f64>().map_or(true, |n| n > max) {
                    failures.push(format!("{}: size={v}, spec maximum {max}", label(row)));
                }
            }
        }
    }
    fail(failures, "page sizes over the spec maximum");
}
