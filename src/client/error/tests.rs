#![allow(clippy::unwrap_used)]
use super::*;
use crate::backend::Backend;
use crate::spec;
use std::collections::BTreeSet;

#[test]
fn test_format_api_error_structured() {
    let body = r#"{"message":"Invalid Input","errors":["name is required"]}"#;
    let url = "https://public-api.drata.com/public/v2/vendors";
    let msg = format_api_error(&Method::POST, url, StatusCode::BAD_REQUEST, None, body);
    assert!(msg.contains("400"));
    assert!(msg.contains("Invalid Input"));
    assert!(msg.contains("name is required"));
    // The failing request is named so the user knows what broke.
    assert!(msg.contains("POST"));
    assert!(msg.contains(url));
}

#[test]
fn test_format_api_error_nested_error_message() {
    let body = r#"{"error":{"message":"forbidden"}}"#;
    let msg = format_api_error(
        &Method::GET,
        "https://public-api.drata.com/public/v2/vendors/1",
        StatusCode::FORBIDDEN,
        None,
        body,
    );
    assert!(msg.contains("forbidden"));
    assert!(!msg.contains("Unknown error"));
}

#[test]
fn test_format_api_error_plain_text() {
    let msg = format_api_error(
        &Method::GET,
        "https://public-api.drata.com/public/v2/vendors/999",
        StatusCode::NOT_FOUND,
        None,
        "not found",
    );
    assert!(msg.contains("non-JSON body (no content type): not found"), "{msg}");
    assert!(msg.contains("404"));
    assert!(msg.contains("not found"));
}

/// Valid JSON whose error shape we don't recognize: the raw body MUST survive
/// instead of being replaced with "Unknown error", and the URL must appear.
#[test]
fn test_format_api_error_no_message_surfaces_body_and_url() {
    let body = r#"{"unexpected":[{"field":"name","detail":"too long"}]}"#;
    let url = "https://public-api.drata.com/public/v2/vendors";
    let msg = format_api_error(&Method::POST, url, StatusCode::BAD_REQUEST, None, body);
    assert!(!msg.contains("Unknown error"), "body must not be hidden: {msg}");
    assert!(msg.contains("too long"), "raw body must survive: {msg}");
    assert!(msg.contains(url));
    assert!(msg.contains("POST"));
}

#[test]
fn agent_422_prints_message_blockers_and_available_actions() {
    let body = r#"{
        "name": "AgentActionNotAvailable", "statusCode": 422, "code": 422,
        "message": "The agent does not offer the finalize action right now.",
        "requestedAction": "finalize",
        "blockers": [
            {"reason": "RESIDUAL_RISK_NOT_REVIEWED", "message": "Review the residual risk first.",
             "resolution": {"type": "UI_ONLY", "action": "Review residual risk"}},
            {"reason": "ASSESSMENT_IN_PROGRESS", "message": "An assessment is running.",
             "resolution": {"type": "WAIT"}}
        ],
        "availableActions": ["stop_assessment"],
        "currentStep": "ASSESS"
    }"#;
    let msg = format_api_error(
        &Method::POST,
        "https://x/vendors/1/security-reviews/2/finalizations",
        StatusCode::UNPROCESSABLE_ENTITY,
        None,
        body,
    );
    assert!(msg.contains("422"), "{msg}");
    assert!(
        msg.contains("The agent does not offer the finalize action right now."),
        "{msg}"
    );
    assert!(
        msg.contains(
            "Blocker RESIDUAL_RISK_NOT_REVIEWED: Review the residual risk first. [UI_ONLY: Review residual risk]"
        ),
        "{msg}"
    );
    assert!(
        msg.contains("Blocker ASSESSMENT_IN_PROGRESS: An assessment is running. [WAIT]"),
        "{msg}"
    );
    assert!(msg.contains("Available actions: stop_assessment"), "{msg}");
    assert!(msg.contains("Current step: ASSESS"), "{msg}");
}

#[test]
fn plain_errors_carry_no_agent_guidance() {
    let msg = format_api_error(
        &Method::GET,
        "https://x/vendors",
        StatusCode::BAD_REQUEST,
        None,
        r#"{"message":"bad"}"#,
    );
    assert!(!msg.contains("Blocker") && !msg.contains("Available actions"), "{msg}");
}

#[test]
fn non_json_body_prints_status_content_type_and_first_line_only() {
    let page = format!(
        "\n  <!DOCTYPE html>\n<html><head><script>{}</script></head></html>\n",
        "x".repeat(20_000)
    );
    let msg = format_api_error(
        &Method::GET,
        "https://api.safebase.io/v1/vendors",
        StatusCode::NOT_FOUND,
        Some("text/html; charset=utf-8"),
        &page,
    );
    assert_eq!(
        msg,
        "API error 404 Not Found on GET https://api.safebase.io/v1/vendors: \
         non-JSON body (text/html; charset=utf-8): <!DOCTYPE html>"
    );
}

#[test]
fn non_json_first_line_is_cut_at_the_cap() {
    let line = "y".repeat(FIRST_LINE_MAX + 50);
    let msg = format_api_error(&Method::GET, "https://x/a", StatusCode::FORBIDDEN, None, &line);
    let shown = format!("{}...", "y".repeat(FIRST_LINE_MAX));
    assert!(
        msg.ends_with(&format!("non-JSON body (no content type): {shown}")),
        "{msg}"
    );
    assert!(!msg.contains(&"y".repeat(FIRST_LINE_MAX + 1)), "{msg}");
}

#[test]
fn empty_error_body_says_so() {
    let msg = format_api_error(
        &Method::DELETE,
        "https://x/a",
        StatusCode::BAD_GATEWAY,
        Some("text/plain"),
        " \n",
    );
    assert_eq!(
        msg,
        "API error 502 Bad Gateway on DELETE https://x/a: empty body (text/plain)"
    );
}

#[test]
fn first_line_skips_blank_lines_and_counts_chars_not_bytes() {
    assert_eq!(first_line("\n\n  a b  \nc"), Some("a b".to_string()));
    assert_eq!(first_line("   "), None);
    let wide = "é".repeat(FIRST_LINE_MAX + 1);
    assert_eq!(first_line(&wide), Some(format!("{}...", "é".repeat(FIRST_LINE_MAX))));
}

/// The distinct `$ref` schema names of every 4xx/5xx JSON response in the
/// Drata spec, `oneOf` members included.
fn error_schemas() -> BTreeSet<String> {
    let spec = Backend::Drata.spec().unwrap();
    let mut names = BTreeSet::new();
    let mut collect = |schema: &Value| {
        let refs = std::iter::once(schema).chain(schema.get("oneOf").and_then(Value::as_array).into_iter().flatten());
        for r in refs.filter_map(|s| s.get("$ref").and_then(Value::as_str)) {
            names.insert(r.trim_start_matches("#/components/schemas/").to_string());
        }
    };
    for item in spec["paths"].as_object().unwrap().values() {
        for op in item.as_object().unwrap().values() {
            let Some(responses) = op.get("responses").and_then(Value::as_object) else {
                continue;
            };
            for (code, resp) in responses {
                if !(code.starts_with('4') || code.starts_with('5')) {
                    continue;
                }
                if let Some(schema) = resp.pointer("/content/application~1json/schema") {
                    collect(schema);
                }
            }
        }
    }
    names
}

/// Every distinct error schema in the live spec, fed through
/// `format_api_error` as the spec's own example: the server's message prints.
/// A schema with no `message` (the per-item exclusion bodies) prints whole.
#[test]
fn every_spec_error_schema_prints_the_server_message() {
    let schemas = error_schemas();
    assert!(
        schemas.contains("ExceptionResponsePublicV2Dto")
            && schemas.contains("AgentActionNotAvailableResponsePublicV2Dto"),
        "walk found {schemas:?}"
    );
    for name in &schemas {
        let mut example = spec::example_for_schema(Backend::Drata, name).unwrap();
        let has_message = example.get("message").is_some();
        let sentinel = format!("server says {name} failed");
        if has_message {
            example["message"] = Value::String(sentinel.clone());
        }
        let body = example.to_string();
        let msg = format_api_error(
            &Method::POST,
            "https://x/op",
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("application/json"),
            &body,
        );
        if has_message {
            assert!(msg.contains(&sentinel), "{name}: {msg}");
        } else {
            assert!(msg.contains(&body), "{name}: body must print whole: {msg}");
        }
        assert!(
            msg.contains("422") && msg.contains("POST https://x/op"),
            "{name}: {msg}"
        );
    }
}
