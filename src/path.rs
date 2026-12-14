//! The one request-path builder.
//!
//! `build(template, ids)` fills a spec path template (`/vendors/{vendorId}`)
//! with ids, in order. Every id is percent-encoded as exactly one segment
//! (`encode_path_segment`), so `1/documents` or `1?x=y` cannot add segments or
//! start a query string. The template must be a path in one of the embedded
//! specs; that is how the builder knows each position's type.
//!
//! A position the op being built types as a number (`type: number` or
//! `integer`, not a `oneOf` that also takes a string such as `code:DCF-37`)
//! takes only a positive integer: digits, not zero. `build` serves every
//! template whose ops agree on each position's type; the one template whose
//! ops disagree (`GET .../records` numeric, `POST` taking `name:` too) must be
//! built with `build_for(method, ...)`, and `build` refuses it. Anything else is a
//! `PathIdError` before any request, which the binary maps to exit 2. The live
//! spec added `minimum: 1` on the evidence ids; zero is rejected everywhere a
//! number is required, since Drata ids start at 1.

use crate::backend::Backend;
use crate::client::encode_path_segment;
use eyre::{Result, eyre};
use serde_json::Value;
use std::fmt::Display;
use thiserror::Error;
use tracing::{debug, trace};

/// A path id the spec types as a number was not a positive integer. A usage
/// error: nothing was sent.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid {name}: {value:?} is not a positive integer (the API types `{name}` in {template} as a number)")]
pub struct PathIdError {
    pub name: String,
    pub value: String,
    pub template: String,
}

/// A path id that is none of the forms the spec accepts at its position (a
/// prefixed natural key without its prefix, a pre-encoded value). A usage
/// error: nothing was sent.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("{message}")]
pub struct PathIdFormError {
    pub message: String,
}

/// True when `err` is a usage error about a path id, which the binary maps to
/// exit 2: nothing was sent.
pub fn is_path_id_error(err: &eyre::Report) -> bool {
    err.chain().any(|e| e.is::<PathIdError>() || e.is::<PathIdFormError>())
}

/// `template` with each `{param}` replaced by the matching id, percent-encoded
/// as one segment. `Err(PathIdError)` when a numeric position gets a non-digit
/// or zero value; any other `Err` is a caller bug (a template no spec has, the
/// wrong number of ids, or a template whose ops disagree on a position's type,
/// which needs `build_for`).
pub fn build(template: &str, ids: &[&dyn Display]) -> Result<String> {
    build_inner(None, template, ids)
}

/// `build` for the op `method template`: each position takes the type that
/// op declares. `Err` (a caller bug) when the template has no such op.
pub fn build_for(method: &str, template: &str, ids: &[&dyn Display]) -> Result<String> {
    build_inner(Some(method), template, ids)
}

fn build_inner(method: Option<&str>, template: &str, ids: &[&dyn Display]) -> Result<String> {
    let names = placeholders(template)?;
    if names.len() != ids.len() {
        return Err(eyre!(
            "path template {template} has {} parameters, got {} ids",
            names.len(),
            ids.len()
        ));
    }
    let (backend, item) = spec_path_item(template)?;
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    for (name, id) in names.iter().zip(ids) {
        let value = id.to_string();
        if is_numeric(item, method, template, name)? && !is_positive_integer(&value) {
            debug!(%backend, template, name, "path id rejected: not a positive integer");
            return Err(PathIdError {
                name: name.to_string(),
                value,
                template: template.to_string(),
            }
            .into());
        }
        let open = rest.find('{').unwrap_or(rest.len());
        let close = rest[open..].find('}').map_or(rest.len(), |c| open + c + 1);
        out.push_str(&rest[..open]);
        out.push_str(&encode_path_segment(&value));
        rest = &rest[close..];
    }
    out.push_str(rest);
    trace!(template, path = %out, "built path");
    Ok(out)
}

/// The `{param}` names of a template, in order. Pure.
fn placeholders(template: &str) -> Result<Vec<&str>> {
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else {
            return Err(eyre!("path template {template} has an unclosed `{{`"));
        };
        names.push(&rest[open + 1..open + len]);
        rest = &rest[open + len + 1..];
    }
    Ok(names)
}

/// The spec path item for `template`, from whichever embedded spec has it. No
/// template is in both (`no_template_is_in_both_specs`).
fn spec_path_item(template: &str) -> Result<(Backend, &'static Value)> {
    for backend in [Backend::Drata, Backend::Safebase] {
        if let Some(item) = backend.spec()?.get("paths").and_then(|p| p.get(template)) {
            return Ok((backend, item));
        }
    }
    Err(eyre!("path template {template} is not a path in any embedded spec"))
}

/// True when the op being built types `name` as a number. With a `method`,
/// that op's own parameters (and the path item's shared ones) decide. With
/// none, every op that declares `name` must agree, or the caller needs
/// `build_for`: a loud `Err`, never the wider type.
fn is_numeric(item: &Value, method: Option<&str>, template: &str, name: &str) -> Result<bool> {
    let shared = item.get("parameters").and_then(Value::as_array);
    let ops: Vec<(&str, &Value)> = match method {
        Some(m) => {
            let key = m.to_ascii_lowercase();
            let op = item
                .get(key.as_str())
                .ok_or_else(|| eyre!("path template {template} has no {} operation", m.to_uppercase()))?;
            vec![(m, op)]
        }
        None => item
            .as_object()
            .into_iter()
            .flat_map(|m| m.iter())
            .filter(|(k, v)| k.as_str() != "parameters" && v.is_object())
            .map(|(k, v)| (k.as_str(), v))
            .collect(),
    };
    let mut verdicts: Vec<(&str, bool)> = Vec::new();
    for (verb, op) in ops {
        if let Some(numeric) = op_types_numeric(op.get("parameters").and_then(Value::as_array), shared, name) {
            verdicts.push((verb, numeric));
        }
    }
    let first = verdicts.first().map(|(_, n)| *n);
    if verdicts.iter().any(|(_, n)| Some(*n) != first) {
        return Err(eyre!(
            "path template {template}: its operations disagree on whether `{name}` is a number ({}); build it with path::build_for",
            verdicts
                .iter()
                .map(|(verb, n)| format!("{} {}", verb.to_uppercase(), if *n { "number" } else { "not a number" }))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(first.unwrap_or(false))
}

/// Whether one op's (or the shared) declaration of path param `name` is a
/// number; `None` when neither declares it. Pure.
fn op_types_numeric(own: Option<&Vec<Value>>, shared: Option<&Vec<Value>>, name: &str) -> Option<bool> {
    let mut seen = false;
    for p in own.into_iter().chain(shared).flatten() {
        if p.get("in").and_then(Value::as_str) != Some("path") || p.get("name").and_then(Value::as_str) != Some(name) {
            continue;
        }
        seen = true;
        let ty = p.get("schema").and_then(|s| s.get("type")).and_then(Value::as_str);
        if !matches!(ty, Some("number" | "integer")) {
            return Some(false);
        }
    }
    seen.then_some(true)
}

/// Digits only, and not zero. Pure.
fn is_positive_integer(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) && value.bytes().any(|b| b != b'0')
}

#[cfg(test)]
mod tests;
