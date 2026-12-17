//! Spec-driven conformance: every command-table row is checked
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
    OBJECT_SAMPLES, all_rows, arg, clear_flag_for, conflicts, content_type, flag_for, leaf, multipart_names,
    path_segments, possible_values, query_pairs, run,
};
use serde_json::Value;
use std::collections::BTreeSet;
use wiremock::MockServer;

/// Query params no flag carries: the drain functions own them.
const DRAIN_OWNED: &[&str] = &["cursor", "nextPage", "size"];

fn fail(failures: Vec<String>, what: &str) {
    assert!(failures.is_empty(), "{what}:\n{}", failures.join("\n"));
}

/// No vacuous pass: a sweep that judged nothing proves nothing.
fn judged(count: usize, what: &str) {
    assert!(count > 0, "{what}: the sweep judged no row");
}

/// A request that carries no `Content-Type` on an op with a request body:
/// `Err` when it sent body bytes anyway, or sent none for a required body.
/// `Ok` only for an empty request on an optional body. Pure.
fn judge_untyped_body(row: &table::Row, op: &Value, req: &wiremock::Request) -> Result<(), String> {
    if !req.body.is_empty() {
        return Err(format!(
            "{}: sent a {}-byte body with no Content-Type",
            label(row),
            req.body.len()
        ));
    }
    if spec::body_required(op) {
        return Err(format!("{}: the spec requires a body; sent none", label(row)));
    }
    Ok(())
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
    let mut seen = 0;
    for (row, op) in all_rows() {
        let params = spec::query_params(op);
        let wanted: Vec<_> = params
            .iter()
            .filter(|(n, _)| !DRAIN_OWNED.contains(&n.as_str()))
            .collect();
        if wanted.is_empty() {
            continue;
        }
        seen += 1;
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
    judged(seen, "query params");
    fail(failures, "query params not sent");
}

/// Test 2: Every JSON-body op's command takes `--data`.
#[test]
fn every_json_body_op_accepts_data() {
    let json_ops: Vec<_> = all_rows()
        .into_iter()
        .filter(|(_, op)| spec::body_content_types(op).iter().any(|c| c == "application/json"))
        .collect();
    judged(json_ops.len(), "JSON-body ops");
    let failures: Vec<String> = json_ops
        .into_iter()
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
    let mut seen = 0;
    for (row, op) in all_rows() {
        if spec::body_content_types(op).is_empty() {
            continue;
        }
        seen += 1;
        let outcome = run(&server, row.argv, row.response).await;
        let Some(req) = outcome.requests.first() else {
            failures.push(format!("{}: sent nothing: {:?}", label(row), outcome.result));
            continue;
        };
        let Some(ct) = content_type(req) else {
            if let Err(why) = judge_untyped_body(row, op, req) {
                failures.push(why);
            }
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
    judged(seen, "body keys");
    fail(failures, "body keys outside the schema");
}

/// Test 4: The request content type is one the op lists. Multipart is allowed for
/// a JSON body that carries a `format: binary` property (the spec contradicts
/// itself there): a rule on the schema's shape, not an op exemption.
#[tokio::test]
async fn content_type_matches_spec() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    let mut seen = 0;
    for (row, op) in all_rows() {
        let listed = spec::body_content_types(op);
        if listed.is_empty() {
            continue;
        }
        seen += 1;
        let outcome = run(&server, row.argv, row.response).await;
        let Some(req) = outcome.requests.first() else {
            failures.push(format!("{}: sent nothing: {:?}", label(row), outcome.result));
            continue;
        };
        let Some(ct) = content_type(req) else {
            if let Err(why) = judge_untyped_body(row, op, req) {
                failures.push(why);
            }
            continue;
        };
        let binary_json = ct == "multipart/form-data"
            && spec::body_schema(op, "application/json").is_some_and(spec::has_binary_property);
        if !listed.contains(&ct) && !binary_json {
            failures.push(format!("{}: sent {ct}, spec lists {listed:?}", label(row)));
        }
    }
    judged(seen, "content types");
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
    let mut seen = 0;
    for (row, _) in all_rows() {
        let names = spec::placeholders(row.path);
        if names.is_empty() {
            continue;
        }
        seen += 1;
        let positions = match id_positions(&server, row, &names).await {
            Ok(p) => p,
            Err(why) => {
                failures.push(format!("{}: {why}", label(row)));
                continue;
            }
        };
        let numeric: Vec<bool> = names
            .iter()
            .map(|n| spec::numeric_position(row.method, row.path, n))
            .collect();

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
    judged(seen, "path ids");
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
    let mut seen = 0;
    for (row, op) in all_rows() {
        let (cmd, _) = leaf(row.argv);
        for (name, values) in enums(op) {
            let flag = flag_for(row.method, row.path, &name);
            let Some(a) = arg(cmd, &flag) else {
                continue;
            };
            seen += 1;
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
    judged(seen, "enum flags");
    fail(failures, "enum flags that differ from the spec");
}

/// Test 7: Every `--example` prints only schema keys and every required key.
#[test]
fn examples_are_valid() {
    use clap::Parser;
    let mut failures = Vec::new();
    let mut seen = 0;
    for (row, op) in all_rows() {
        let (cmd, depth) = leaf(row.argv);
        if arg(cmd, "example").is_none() {
            continue;
        }
        seen += 1;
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
        let objects: Vec<&Value> = match &value {
            Value::Array(items) if items.is_empty() => {
                failures.push(format!("{}: --example is an empty array", label(row)));
                continue;
            }
            Value::Array(items) => items.iter().collect(),
            other => vec![other],
        };
        let (props, required) = spec::properties(spec::object_schema(schema));
        for (i, object) in objects.into_iter().enumerate() {
            let Some(object) = object.as_object() else {
                failures.push(format!("{}: --example element {i} is not an object", label(row)));
                continue;
            };
            for key in object.keys() {
                if !props.contains_key(key) {
                    failures.push(format!(
                        "{}: --example element {i} key `{key}` not in the schema",
                        label(row)
                    ));
                }
            }
            for key in &required {
                if !object.contains_key(key) {
                    failures.push(format!("{}: --example element {i} lacks required `{key}`", label(row)));
                }
            }
        }
    }
    judged(seen, "--example rows");
    fail(failures, "invalid --example output");
}

/// Test 8: Every nullable body field that has a flag has `--clear-<field>`.
#[test]
fn nullable_fields_can_be_cleared() {
    let mut failures = Vec::new();
    let mut seen = 0;
    for (row, op) in all_rows() {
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
            seen += 1;
            let clear = clear_flag_for(row.method, row.path, &name);
            if arg(cmd, &clear).is_none() {
                failures.push(format!(
                    "{}: nullable `{name}` has --{flag} but no --{clear}",
                    label(row)
                ));
            }
        }
    }
    judged(seen, "nullable fields");
    fail(failures, "nullable fields that cannot be cleared");
}

/// Test 9: Beta ops' help ends `(beta)`; superseded ops' help ends
/// `(superseded by <op>)`; no other help carries either label.
#[test]
fn help_labels_match_spec() {
    let mut failures = Vec::new();
    let mut labelled = 0;
    for (row, op) in all_rows() {
        labelled += usize::from(spec::is_beta(op) || spec::is_superseded(op));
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
    judged(labelled, "beta or superseded ops");
    fail(failures, "help labels that differ from the spec");
}

/// Test 10: Every list row whose op declares `size` sends it on every page
/// request, no larger than the op's `size` maximum.
#[tokio::test]
async fn list_page_size_within_spec() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    let mut seen = 0;
    for (row, op) in all_rows() {
        // A single-object GET whose spec also lists `size` (event, control
        // and monitor get) is not a list row: nothing to page.
        let Some(size) = spec::query_params(op)
            .get("size")
            .copied()
            .filter(|_| spec::returns_list(op))
        else {
            continue;
        };
        let Some(max) = spec::param_schema(size).get("maximum").and_then(Value::as_f64) else {
            failures.push(format!(
                "{}: the spec's `size` has no maximum to check against",
                label(row)
            ));
            continue;
        };
        seen += 1;
        let outcome = run(&server, row.argv, row.response).await;
        if outcome.requests.is_empty() {
            failures.push(format!("{}: sent nothing: {:?}", label(row), outcome.result));
        }
        for req in &outcome.requests {
            let sizes: Vec<String> = query_pairs(req)
                .into_iter()
                .filter(|(k, _)| k == "size")
                .map(|(_, v)| v)
                .collect();
            if sizes.is_empty() {
                failures.push(format!("{}: sent no `size` ({:?})", label(row), req.url.query()));
            }
            for v in sizes {
                if v.parse::<f64>().map_or(true, |n| n > max) {
                    failures.push(format!("{}: size={v}, spec maximum {max}", label(row)));
                }
            }
        }
    }
    judged(seen, "list rows");
    fail(failures, "page sizes over the spec maximum, or missing");
}

/// Run the built binary with `argv` against `server` answering one page of
/// two rows, and require stdout to be exactly those two rows as NDJSON.
async fn streams_ndjson(server: &MockServer, argv: &[&str]) -> Result<(), String> {
    use wiremock::matchers::any;
    use wiremock::{Mock, ResponseTemplate};
    server.reset().await;
    let page = serde_json::json!({"data": [{"id": 1}, {"id": 2}], "pagination": {"cursor": null}});
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(page))
        .mount(server)
        .await;
    let scratch = tempfile::tempdir().map_err(|e| e.to_string())?;
    let uri = server.uri();
    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    let out = tokio::task::spawn_blocking(move || {
        std::process::Command::new(env!("CARGO_BIN_EXE_drata"))
            .args(&argv)
            .env("DRATA_TEST_BASE_URL", uri)
            .env("DRATA_API_KEY", "drata-test-key")
            .env_remove("DRATA_PROFILE")
            .env("XDG_CONFIG_HOME", scratch.path())
            .env("XDG_DATA_HOME", scratch.path())
            .env("XDG_CACHE_HOME", scratch.path())
            .env_remove("DRATA_NO_RETRY_429")
            .env_remove("DRATA_REQUESTS_PER_MINUTE")
            .output()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!(
            "exit {:?}: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let lines: Vec<Value> = stdout
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()
        .map_err(|e| format!("stdout is not NDJSON ({e}): {stdout}"))?;
    if lines != [serde_json::json!({"id": 1}), serde_json::json!({"id": 2})] {
        return Err(format!("stdout is not the two rows, one per line: {stdout}"));
    }
    Ok(())
}

/// Test 11: Every cursor-paginated GET list takes `--all` (the plan's Lists
/// rule: `{"data": [...]}` without it, NDJSON with it), and the binary run
/// with it prints each row on its own line; no other row offers `--all`.
#[tokio::test]
async fn every_cursor_list_streams_with_all() {
    let server = MockServer::start().await;
    let mut failures = Vec::new();
    let mut seen = 0;
    for (row, op) in all_rows() {
        let (cmd, _) = leaf(row.argv);
        if row.method != "GET" || !spec::is_cursor_list(op) {
            if arg(cmd, "all").is_some() {
                failures.push(format!("{}: --all on an op that is not a cursor list", label(row)));
            }
            continue;
        }
        seen += 1;
        if arg(cmd, "all").is_none() {
            failures.push(format!("{}: a cursor list with no --all", label(row)));
            continue;
        }
        let argv: Vec<&str> = row.argv.iter().copied().chain(["--all"]).collect();
        if let Err(why) = streams_ndjson(&server, &argv).await {
            failures.push(format!("{}: `--all`: {why}", label(row)));
        }
    }
    judged(seen, "cursor lists");
    fail(failures, "cursor lists without --all");
}
