//! Error-body formatting, shared by every Drata and SafeBase request.
//!
//! A JSON error body prints the server's `message` (plus `errors[]` details
//! and the agent review's guidance); JSON without a message prints whole, so a
//! Drata error is never hidden behind "Unknown error". A body that is not JSON
//! (a Next.js 404 page, a Cloudflare challenge, an S3-style XML error) prints
//! its content type and first non-blank line, cut at `FIRST_LINE_MAX` chars:
//! never the whole page (SafeBase shakedown item 4).

use reqwest::{Method, StatusCode};
use serde_json::Value;

/// Longest first line of a non-JSON error body printed, in chars.
pub(crate) const FIRST_LINE_MAX: usize = 200;

/// Format an API error response into a human-readable message naming the
/// failing `METHOD url`. `content_type` is the response's `Content-Type`
/// header, if any.
pub(crate) fn format_api_error(
    method: &Method,
    url: &str,
    status: StatusCode,
    content_type: Option<&str>,
    body: &str,
) -> String {
    // Always name the request that failed. The key lives in a header, not the
    // URL, so this leaks nothing - and "which call broke" is the first question.
    let target = format!("{} {}", method, url);

    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        let content_type = content_type.unwrap_or("no content type");
        return match first_line(body) {
            Some(line) => format!("API error {status} on {target}: non-JSON body ({content_type}): {line}"),
            None => format!("API error {status} on {target}: empty body ({content_type})"),
        };
    };

    // Drata's envelope: `{ "message": "...", "errors": [...] }`. Also try a
    // nested `error.message` and a bare-string `error` for robustness.
    let message: Option<String> = parsed
        .get("message")
        .and_then(|m| m.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            parsed
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        })
        .or_else(|| parsed.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()));

    let details: Vec<String> = parsed
        .get("errors")
        .and_then(|e| e.as_array())
        .map(|arr| {
            arr.iter()
                .map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string()))
                .collect()
        })
        .unwrap_or_default();

    match message {
        Some(m) => {
            let mut s = format!("API error {} on {}: {}", status, target, m);
            if !details.is_empty() {
                s.push_str(&format!("\nDetails: {}", details.join("; ")));
            }
            s.push_str(&agent_guidance(&parsed));
            s
        }
        // No message at the expected path: surface the JSON body verbatim so
        // the real error is never hidden behind "Unknown error".
        None => format!("API error {} on {}: {}", status, target, body.trim()),
    }
}

/// The first non-blank line of `body`, trimmed and cut at `FIRST_LINE_MAX`
/// chars (`...` marks a cut). `None` for an empty or all-blank body. Pure.
pub(crate) fn first_line(body: &str) -> Option<String> {
    let line = body.lines().map(str::trim).find(|l| !l.is_empty())?;
    if line.chars().count() <= FIRST_LINE_MAX {
        return Some(line.to_string());
    }
    let cut: String = line.chars().take(FIRST_LINE_MAX).collect();
    Some(format!("{cut}..."))
}

/// The agent review's 422 (`AgentActionNotAvailableResponsePublicV2Dto`)
/// carries what to do next beside its `message`: one line per blocker
/// (`reason: message [resolution]`), the actions available now, and the
/// current step. Empty for any body without those keys.
fn agent_guidance(parsed: &Value) -> String {
    let mut out = String::new();
    if let Some(blockers) = parsed.get("blockers").and_then(|b| b.as_array()) {
        for b in blockers {
            let reason = b.get("reason").and_then(|v| v.as_str()).unwrap_or("UNKNOWN");
            let message = b.get("message").and_then(|v| v.as_str()).unwrap_or("");
            out.push_str(&format!("\nBlocker {}: {}", reason, message));
            let resolution = b.get("resolution");
            let r_type = resolution.and_then(|r| r.get("type")).and_then(|v| v.as_str());
            let r_action = resolution.and_then(|r| r.get("action")).and_then(|v| v.as_str());
            match (r_type, r_action) {
                (Some(t), Some(a)) => out.push_str(&format!(" [{}: {}]", t, a)),
                (Some(t), None) => out.push_str(&format!(" [{}]", t)),
                _ => {}
            }
        }
    }
    if let Some(actions) = parsed.get("availableActions").and_then(|a| a.as_array()) {
        let names: Vec<&str> = actions.iter().filter_map(|a| a.as_str()).collect();
        let shown = if names.is_empty() { "none".to_string() } else { names.join(", ") };
        out.push_str(&format!("\nAvailable actions: {}", shown));
    }
    if let Some(step) = parsed.get("currentStep").and_then(|s| s.as_str()) {
        out.push_str(&format!("\nCurrent step: {}", step));
    }
    out
}

#[cfg(test)]
mod tests;
