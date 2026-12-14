//! Spec reads for the conformance tests: the op behind a command-table row,
//! its query params, its request-body schemas, resolved through `$ref`,
//! `allOf`, `oneOf` and `anyOf`.

use drata_cli::backend::Backend;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub fn root() -> &'static Value {
    Backend::Drata.spec().expect("embedded Drata spec parses")
}

/// The spec op for `method path`. Every command-table row names one
/// (`tests/coverage.rs`), so a miss is a table bug.
pub fn op(method: &str, path: &str) -> &'static Value {
    root()
        .get("paths")
        .and_then(|p| p.get(path))
        .and_then(|item| item.get(method.to_lowercase()))
        .unwrap_or_else(|| panic!("no spec op {method} {path}"))
}

/// Follow `$ref` until a schema with no `$ref`.
pub fn resolve(schema: &'static Value) -> &'static Value {
    let mut s = schema;
    while let Some(r) = s.get("$ref").and_then(Value::as_str) {
        let name = r.rsplit('/').next().unwrap_or(r);
        s = root()
            .pointer(&format!("/components/schemas/{name}"))
            .unwrap_or_else(|| panic!("dangling $ref {r}"));
    }
    s
}

/// The params of `op` with `in: query`, by name.
pub fn query_params(op: &'static Value) -> BTreeMap<String, &'static Value> {
    params_in(op, "query")
}

fn params_in(op: &'static Value, place: &str) -> BTreeMap<String, &'static Value> {
    op.get("parameters")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(resolve)
        .filter(|p| p.get("in").and_then(Value::as_str) == Some(place))
        .filter_map(|p| Some((p.get("name")?.as_str()?.to_string(), p)))
        .collect()
}

/// The param's schema, resolved.
pub fn param_schema(param: &'static Value) -> &'static Value {
    resolve(param.get("schema").unwrap_or(&Value::Null))
}

/// The content types the op's request body lists.
pub fn body_content_types(op: &Value) -> Vec<String> {
    op.pointer("/requestBody/content")
        .and_then(Value::as_object)
        .map(|c| c.keys().cloned().collect())
        .unwrap_or_default()
}

/// True when the op's `requestBody` is `required: true`.
pub fn body_required(op: &Value) -> bool {
    op.pointer("/requestBody/required").and_then(Value::as_bool) == Some(true)
}

/// The properties of the op's 2xx JSON response schema (first 2xx listed).
fn success_properties(op: &'static Value) -> BTreeMap<String, &'static Value> {
    let Some(responses) = op.get("responses").and_then(Value::as_object) else {
        return BTreeMap::new();
    };
    responses
        .iter()
        .filter(|(code, _)| code.starts_with('2'))
        .find_map(|(_, r)| r.pointer("/content/application~1json/schema"))
        .map(|schema| properties(schema).0)
        .unwrap_or_default()
}

/// True when the op answers a list: its 2xx JSON body's `data` is an array.
pub fn returns_list(op: &'static Value) -> bool {
    success_properties(op)
        .get("data")
        .is_some_and(|d| resolve(d).get("type").and_then(Value::as_str) == Some("array"))
}

/// True when the op is a cursor-paginated list: it answers a list with a
/// `pagination` object and takes a `cursor` query param.
pub fn is_cursor_list(op: &'static Value) -> bool {
    returns_list(op) && success_properties(op).contains_key("pagination") && query_params(op).contains_key("cursor")
}

/// The op's request-body schema for `content_type`, resolved.
pub fn body_schema(op: &'static Value, content_type: &str) -> Option<&'static Value> {
    op.get("requestBody")
        .and_then(|rb| rb.get("content"))
        .and_then(|c| c.get(content_type))
        .and_then(|c| c.get("schema"))
        .map(resolve)
}

/// The object a body carries: an array body's item schema, else the body.
pub fn object_schema(schema: &'static Value) -> &'static Value {
    if schema.get("type").and_then(Value::as_str) == Some("array") {
        resolve(schema.get("items").unwrap_or(&Value::Null))
    } else {
        schema
    }
}

/// Every property of an object schema, by name, unresolved, and the names it
/// requires. `allOf` members merge; `oneOf`/`anyOf` members contribute their
/// properties but no requirement, since only one branch applies.
pub fn properties(schema: &'static Value) -> (BTreeMap<String, &'static Value>, BTreeSet<String>) {
    let mut props = BTreeMap::new();
    let mut required = BTreeSet::new();
    collect(resolve(schema), true, &mut props, &mut required);
    (props, required)
}

fn collect(
    schema: &'static Value,
    binding: bool,
    props: &mut BTreeMap<String, &'static Value>,
    required: &mut BTreeSet<String>,
) {
    if let Some(p) = schema.get("properties").and_then(Value::as_object) {
        for (k, v) in p {
            props.insert(k.clone(), v);
        }
    }
    if binding {
        for r in schema.get("required").and_then(Value::as_array).into_iter().flatten() {
            if let Some(name) = r.as_str() {
                required.insert(name.to_string());
            }
        }
    }
    for member in schema.get("allOf").and_then(Value::as_array).into_iter().flatten() {
        collect(resolve(member), binding, props, required);
    }
    for key in ["oneOf", "anyOf"] {
        for member in schema.get(key).and_then(Value::as_array).into_iter().flatten() {
            collect(resolve(member), false, props, required);
        }
    }
}

/// A schema's enum values as strings: its own `enum`, or its array items'.
/// Empty when it is not an enum.
pub fn enum_values(schema: &'static Value) -> Vec<String> {
    let s = resolve(schema);
    let s = if s.get("type").and_then(Value::as_str) == Some("array") {
        resolve(s.get("items").unwrap_or(&Value::Null))
    } else {
        s
    };
    s.get("enum")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
        .collect()
}

/// True when a property is nullable on the property or on what it references.
pub fn nullable(prop: &'static Value) -> bool {
    prop.get("nullable").and_then(Value::as_bool) == Some(true)
        || resolve(prop).get("nullable").and_then(Value::as_bool) == Some(true)
}

/// True when a schema has a `format: binary` property (top level).
pub fn has_binary_property(schema: &'static Value) -> bool {
    let (props, _) = properties(schema);
    props.values().any(|p| {
        let r = resolve(p);
        r.get("format").and_then(Value::as_str) == Some("binary")
            || r.get("items")
                .map(resolve)
                .and_then(|i| i.get("format"))
                .and_then(Value::as_str)
                == Some("binary")
    })
}

/// A path position is numeric when the op `method path` types it `number |
/// integer` (the rule `path::build_for` applies; `path::build` refuses a
/// template whose ops disagree).
pub fn numeric_position(method: &str, path: &str, name: &str) -> bool {
    let item = root()
        .get("paths")
        .and_then(|p| p.get(path))
        .unwrap_or_else(|| panic!("no spec path {path}"));
    let op = item
        .get(method.to_ascii_lowercase().as_str())
        .unwrap_or_else(|| panic!("no spec op {method} {path}"));
    let mut seen = false;
    for p in op.get("parameters").and_then(Value::as_array).into_iter().flatten() {
        let p = resolve(p);
        if p.get("in").and_then(Value::as_str) != Some("path") || p.get("name").and_then(Value::as_str) != Some(name) {
            continue;
        }
        seen = true;
        let ty = p
            .get("schema")
            .map(resolve)
            .and_then(|s| s.get("type"))
            .and_then(Value::as_str);
        if !matches!(ty, Some("number" | "integer")) {
            return false;
        }
    }
    seen
}

/// The prefix a string id takes at a path position, from the spec's string
/// branch ("prefixed with 'roleArn:'") or the param's own description ("of the
/// form 'email:value'"); empty when the spec names none.
pub fn string_prefix(path: &str, name: &str) -> String {
    let item = root().get("paths").and_then(|p| p.get(path)).unwrap_or(&Value::Null);
    for op in item.as_object().into_iter().flat_map(|m| m.values()) {
        for p in op.get("parameters").and_then(Value::as_array).into_iter().flatten() {
            let p = resolve(p);
            if p.get("in").and_then(Value::as_str) != Some("path")
                || p.get("name").and_then(Value::as_str) != Some(name)
            {
                continue;
            }
            let own = p.get("description").and_then(Value::as_str).unwrap_or("");
            if let Some(rest) = own.split("of the form '").nth(1)
                && let Some(form) = rest.split('\'').next()
                && let Some(prefix) = form.strip_suffix("value")
            {
                return prefix.to_string();
            }
            let branches = p
                .pointer("/schema/oneOf")
                .and_then(Value::as_array)
                .into_iter()
                .flatten();
            for branch in branches {
                let description = branch.get("description").and_then(Value::as_str).unwrap_or("");
                if let Some(rest) = description.split("prefixed with '").nth(1)
                    && let Some(prefix) = rest.split('\'').next()
                {
                    return prefix.to_string();
                }
            }
        }
    }
    String::new()
}

/// The `{name}` placeholders of a template, in order.
pub fn placeholders(template: &str) -> Vec<String> {
    template
        .split('/')
        .filter(|s| s.starts_with('{') && s.ends_with('}'))
        .map(|s| s[1..s.len() - 1].to_string())
        .collect()
}

/// Beta: the spec marks the summary with the test-tube emoji.
pub fn is_beta(op: &Value) -> bool {
    op.get("summary")
        .and_then(Value::as_str)
        .is_some_and(|s| s.contains('\u{1f9ea}'))
}

/// Superseded: the description starts "Superseded by", or says "Use ...
/// instead" on an op whose operationId ends `Legacy`.
pub fn is_superseded(op: &Value) -> bool {
    let description = op.get("description").and_then(Value::as_str).unwrap_or("").trim();
    let legacy = op
        .get("operationId")
        .and_then(Value::as_str)
        .is_some_and(|id| id.ends_with("Legacy"));
    description.starts_with("Superseded by")
        || (legacy && description.starts_with("Use ") && description.contains("instead"))
}
