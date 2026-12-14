//! Coverage test: every spec operation has a curated command.
//!
//! The curated set is counted from the command table
//! (`tests/commands/table.rs`): one row per operation, each dispatched by
//! `tests/commands.rs` and observed on the wire. Coverage is equality, not a
//! floor: `curated_coverage_is_complete` asserts the table reaches exactly
//! `EXPECTED_OPERATIONS`, and `raw_only_is_empty` fails printing every spec
//! operation (`METHOD path`) that has no row. There is no exemption list, so a
//! spec refresh that adds an operation stays red until its command lands.
//!
//! `raw` still reaches any method and path; `every_operation_is_reachable`
//! keeps checking that each op is routable, and the SafeBase tests below
//! check the same for `drata safebase raw`.

use drata_cli::backend::Backend;
use drata_cli::spec::{self, Operation};

/// Operation count of the committed spec: a tripwire that fails on every spec refresh,
/// so a refresh is a deliberate, reviewed change.
const EXPECTED_OPERATIONS: usize = 345;

/// Operation count of the committed SafeBase spec (`spec/safebase-openapi-v1.json`).
const EXPECTED_SAFEBASE_OPERATIONS: usize = 47;

/// The command table (`tests/commands/table.rs`). Only `method` and `path`
/// are read here; `tests/commands.rs` reads the argv and response of each row.
#[allow(dead_code)]
#[path = "commands/table.rs"]
mod table;

/// The curated set, derived from the command table: every `(method, path)`
/// here is reached by a command that `tests/commands.rs` dispatches and
/// observes on the wire.
fn curated() -> Vec<(&'static str, &'static str)> {
    table::rows().map(|r| (r.method, r.path)).collect()
}

fn is_curated(op: &Operation) -> bool {
    curated().iter().any(|(m, p)| *m == op.method && *p == op.path)
}

/// An operation is reachable via `raw` iff it is routable: a known upper-cased
/// method and an absolute path template.
fn raw_reachable(op: &Operation) -> bool {
    matches!(op.method.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE") && op.path.starts_with('/')
}

#[test]
fn every_operation_is_reachable() {
    let ops = spec::operations(Backend::Drata).expect("spec operations parse");
    assert_eq!(
        ops.len(),
        EXPECTED_OPERATIONS,
        "expected {EXPECTED_OPERATIONS} operations"
    );

    let unreachable: Vec<&Operation> = ops.iter().filter(|op| !is_curated(op) && !raw_reachable(op)).collect();

    assert!(
        unreachable.is_empty(),
        "these operations are reachable by neither a curated command nor raw: {:#?}",
        unreachable
            .iter()
            .map(|op| format!("{} {}", op.method, op.path))
            .collect::<Vec<_>>()
    );
}

/// `drata safebase raw` reaches every SafeBase op, so every op must be
/// routable through it. Unlike Drata's, one op
/// (`PATCH /accounts/{id}`) has no `operationId`, so none is required.
#[test]
fn every_safebase_operation_is_reachable_through_raw() {
    let ops = spec::operations(Backend::Safebase).expect("spec operations parse");
    assert_eq!(
        ops.len(),
        EXPECTED_SAFEBASE_OPERATIONS,
        "expected {EXPECTED_SAFEBASE_OPERATIONS} SafeBase operations"
    );
    let unreachable: Vec<String> = ops
        .iter()
        .filter(|op| !raw_reachable(op))
        .map(|op| format!("{} {}", op.method, op.path))
        .collect();
    assert!(
        unreachable.is_empty(),
        "unreachable SafeBase operations: {unreachable:#?}"
    );
    assert!(
        ops.iter().any(|op| op.method == "PATCH"),
        "SafeBase has PATCH operations; raw must reach them"
    );
}

/// The SafeBase ops the curated `drata safebase` verbs reach, one per verb
/// (`tests/safebase_reads.rs` and `tests/safebase_writes.rs` send each and
/// assert it on the wire): reads `account list|get|url`, `member list`,
/// `document list|get|types`, `request list`, `kb search`; writes `document
/// upload` (POST then PUT `/documents/upload`), `request approve|decline`,
/// `member add|remove`, `kb add|update`.
const CURATED: &[(&str, &str)] = &[
    ("GET", "/accounts"),
    ("GET", "/accounts/{id}"),
    ("GET", "/accounts/{id}/url"),
    ("GET", "/accounts/members"),
    ("GET", "/documents"),
    ("GET", "/document/{id}"),
    ("GET", "/document-types"),
    ("GET", "/requests"),
    ("GET", "/kb/search"),
    ("POST", "/documents/upload"),
    ("PUT", "/documents/upload"),
    ("POST", "/requests/{requestId}/approve"),
    ("POST", "/requests/{requestId}/decline"),
    ("POST", "/accounts/{id}/members"),
    ("DELETE", "/accounts/{id}/members"),
    ("POST", "/kb/entries"),
    ("PATCH", "/kb/entries/{id}"),
];

#[test]
fn every_curated_safebase_entry_matches_a_spec_operation() {
    let ops = spec::operations(Backend::Safebase).expect("spec operations parse");
    for (method, path) in CURATED {
        assert!(
            ops.iter().any(|op| op.method == *method && op.path == *path),
            "curated SafeBase entry `{method} {path}` has no matching spec operation"
        );
    }
}

#[test]
fn curated_safebase_entries_are_unique() {
    let mut seen = std::collections::BTreeSet::new();
    for entry in CURATED {
        assert!(seen.insert(entry), "duplicate curated SafeBase entry {entry:?}");
    }
}

#[test]
fn safebase_questionnaire_upload_matches_the_documented_multipart_fields() {
    let spec = Backend::Safebase.spec().expect("spec parses");
    let schema = &spec["paths"]["/questionnaires"]["post"]["requestBody"]["content"]["multipart/form-data"]["schema"]["properties"];
    for field in ["qnr", "accountId", "productId", "dueDate", "notes"] {
        assert!(schema.get(field).is_some(), "POST /questionnaires lacks field {field}");
    }
}

#[test]
fn every_curated_entry_matches_a_real_operation() {
    let ops = spec::operations(Backend::Drata).expect("spec operations parse");
    for (method, path) in curated() {
        let found = ops.iter().any(|op| op.method == method && op.path == path);
        assert!(
            found,
            "curated entry `{} {}` has no matching spec operation",
            method, path
        );
    }
}

#[test]
fn curated_coverage_is_complete() {
    let ops = spec::operations(Backend::Drata).expect("spec operations parse");
    let total = ops.len();
    let curated = ops.iter().filter(|op| is_curated(op)).count();
    let pct = (curated as f64 / total as f64) * 100.0;

    // Print before asserting so a failing run still shows the count.
    println!(
        "curated coverage: {}/{} operations ({:.1}%); raw covers all {}",
        curated, total, pct, total
    );

    assert_eq!(total, EXPECTED_OPERATIONS);
    assert_eq!(
        curated, EXPECTED_OPERATIONS,
        "curated coverage must equal the spec: {curated} of {EXPECTED_OPERATIONS} ops have a command-table row \
         (`raw_only_is_empty` names the rest)"
    );
}

/// Every spec op with no command-table row, as `METHOD path`.
fn raw_only() -> Vec<String> {
    let ops = spec::operations(Backend::Drata).expect("spec operations parse");
    ops.iter()
        .filter(|op| !is_curated(op))
        .map(|op| format!("{} {}", op.method, op.path))
        .collect()
}

#[test]
fn raw_only_is_empty() {
    let missing = raw_only();
    for op in &missing {
        println!("raw-only: {op}");
    }
    assert!(
        missing.is_empty(),
        "{} spec operation(s) have no curated command (add a command and its command-table row):\n{}",
        missing.len(),
        missing.join("\n")
    );
}

#[test]
fn operation_level_tags_match_the_committed_spec() {
    let tags = spec::operation_tags(Backend::Drata).expect("operation tags parse");
    assert_eq!(tags.len(), 55);
    assert!(tags.contains(&"Audit Requests".to_string()));
    assert!(tags.contains(&"Procurement Connection Mappings".to_string()));
}
