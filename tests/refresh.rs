//! `bin/refresh-spec` offline: every run points `--url` at a `file://`
//! page-data in a temp dir and `--spec` / `--index` at temp copies, so the
//! committed files and Drata's docs site are never touched.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn embedded() -> Value {
    let text = std::fs::read_to_string(repo().join("spec/drata-openapi-v2.json")).expect("embedded spec");
    serde_json::from_str(&text).expect("spec JSON")
}

/// The Gatsby page-data wrapper around `spec`, the shape the docs site serves.
fn page_data(spec: &Value) -> Value {
    let store = json!({"definition": {"data": spec}}).to_string();
    json!({"result": {"data": {"contentItem": {"data": {"redocStoreStr": store}}}}})
}

/// A temp dir holding a copy of the embedded spec and the committed index,
/// plus `page.json` wrapping `live`.
struct Scratch {
    dir: tempfile::TempDir,
}

impl Scratch {
    fn new(live: &Value) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::copy(repo().join("spec/drata-openapi-v2.json"), dir.path().join("spec.json")).expect("copy spec");
        std::fs::copy(repo().join("docs/drata/endpoint-index.md"), dir.path().join("index.md")).expect("copy index");
        std::fs::write(dir.path().join("page.json"), page_data(live).to_string()).expect("page-data");
        Scratch { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.path(name)).expect("read")
    }

    fn run(&self, extra: &[&str]) -> Output {
        let url = format!("file://{}", self.path("page.json").display());
        Command::new(repo().join("bin/refresh-spec"))
            .args(["--url", &url])
            .arg("--spec")
            .arg(self.path("spec.json"))
            .arg("--index")
            .arg(self.path("index.md"))
            .args(extra)
            .output()
            .expect("run bin/refresh-spec")
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn assert_untouched(scratch: &Scratch, spec: &[u8], index: &[u8]) {
    assert!(scratch.bytes("spec.json") == spec, "the spec was rewritten");
    assert!(scratch.bytes("index.md") == index, "the index was rewritten");
}

fn file_bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).expect("read")
}

#[test]
fn check_and_index_only_conflict_exits_2_and_writes_nothing() {
    let scratch = Scratch::new(&embedded());
    std::fs::write(scratch.path("index.md"), "stale\n").expect("perturb index");
    let out = scratch.run(&["--check", "--index-only"]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(stderr(&out).contains("not allowed with"), "{}", stderr(&out));
    assert_eq!(scratch.bytes("index.md"), b"stale\n", "--check never writes");
}

/// Audit round 3, cheap-win 5(c): a page-data spec that has `paths` but lacks
/// `openapi`, `info` or `servers` exits 1 naming the key; neither file moves.
#[test]
fn a_partial_spec_exits_1_naming_the_key_and_leaves_both_files() {
    let full = embedded();
    let mut cases: Vec<(Value, &str)> = vec![(json!({"paths": {}}), "definition.data.openapi")];
    for key in ["openapi", "info", "servers"] {
        let mut partial = full.clone();
        partial.as_object_mut().expect("object").remove(key);
        cases.push((partial, key));
    }
    let mut no_version = full.clone();
    no_version["info"].as_object_mut().expect("info").remove("version");
    cases.push((no_version, "info.version"));

    for (live, key) in cases {
        let scratch = Scratch::new(&live);
        let (spec, index) = (scratch.bytes("spec.json"), scratch.bytes("index.md"));
        let out = scratch.run(&[]);
        assert_eq!(out.status.code(), Some(1), "{key}: stderr: {}", stderr(&out));
        assert!(stderr(&out).contains(key), "{key}: {}", stderr(&out));
        assert_untouched(&scratch, &spec, &index);
    }
}

#[test]
fn a_full_spec_writes_the_spec_and_a_byte_stable_index() {
    let scratch = Scratch::new(&embedded());
    let committed_index = file_bytes(&repo().join("docs/drata/endpoint-index.md"));
    let out = scratch.run(&[]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let written: Value = serde_json::from_slice(&scratch.bytes("spec.json")).expect("written spec");
    assert_eq!(written, embedded());
    assert_eq!(scratch.bytes("index.md"), committed_index);

    let check = scratch.run(&["--check"]);
    assert_eq!(check.status.code(), Some(0), "stderr: {}", stderr(&check));
}

#[test]
fn index_only_regenerates_the_committed_index_offline() {
    let scratch = Scratch::new(&embedded());
    std::fs::write(scratch.path("index.md"), "stale\n").expect("perturb index");
    std::fs::remove_file(scratch.path("page.json")).expect("no page-data: offline");
    let out = scratch.run(&["--index-only"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(
        scratch.bytes("index.md"),
        file_bytes(&repo().join("docs/drata/endpoint-index.md"))
    );
}

/// The README documents `otto spec-refresh --index-only`; the task must
/// declare and forward it.
#[test]
fn otto_spec_refresh_forwards_index_only() {
    let otto = std::fs::read_to_string(repo().join(".otto.yml")).expect(".otto.yml");
    let task = otto.split("\n  spec-refresh:\n").nth(1).expect("spec-refresh task");
    let task = task.split("\n  # ").next().expect("task body");
    assert!(task.contains("--index-only:"), "param not declared: {task}");
    assert!(task.contains("args+=(--index-only)"), "flag not forwarded: {task}");
}

/// The first `$ref` schema name under `GET /access-review-applications` 200.
const REF_OP: &str = "GET /access-review-applications";
const REF_SCHEMA: &str = "AccessReviewApplicationsResponsePublicV2Dto";

/// Audit round 3 follow-up: a page-data whose only difference is one property
/// inside a referenced component schema must fail `--check` and name the op.
#[test]
fn check_reports_a_change_only_inside_a_referenced_component() {
    let mut live = embedded();
    live["components"]["schemas"][REF_SCHEMA]["properties"]["driftProbe"] = json!({"type": "string"});
    let scratch = Scratch::new(&live);
    let out = scratch.run(&["--check"]);
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(1), "stdout: {stdout}\nstderr: {}", stderr(&out));
    assert!(stdout.contains(&format!("changed {REF_OP}: response")), "{stdout}");
    assert!(!stdout.contains("outside paths"), "{stdout}");
}

#[test]
fn check_on_an_identical_spec_exits_0() {
    let scratch = Scratch::new(&embedded());
    let out = scratch.run(&["--check"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

/// A component no op references still fails `--check`: changed, added, removed.
#[test]
fn check_reports_unreferenced_component_changes() {
    let mut live = embedded();
    let schemas = live["components"]["schemas"].as_object_mut().expect("schemas");
    schemas.insert("OrphanAdded".into(), json!({"type": "object"}));
    let scratch = Scratch::new(&live);
    let out = scratch.run(&["--check"]);
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("added   #/components/schemas/OrphanAdded (no op references it)"),
        "{stdout}"
    );

    // Embedded carries an orphan, live drops it: removed. Same orphan edited: changed.
    let mut with_orphan = embedded();
    with_orphan["components"]["schemas"]["OrphanOld"] = json!({"type": "object"});
    let mut edited = with_orphan.clone();
    edited["components"]["schemas"]["OrphanOld"] = json!({"type": "string"});
    for (spec_on_disk, live, want) in [
        (
            &with_orphan,
            embedded(),
            "removed #/components/schemas/OrphanOld (no op references it)",
        ),
        (
            &with_orphan,
            edited,
            "changed #/components/schemas/OrphanOld (no op references it)",
        ),
    ] {
        let scratch = Scratch::new(&live);
        std::fs::write(scratch.path("spec.json"), spec_on_disk.to_string()).expect("embedded copy");
        let out = scratch.run(&["--check"]);
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        assert_eq!(out.status.code(), Some(1), "{stdout}");
        assert!(stdout.contains(want), "{stdout}");
    }
}

/// A self-referencing schema must not hang resolution, and a change inside it
/// still shows on the op that reaches it.
#[test]
fn check_resolves_cyclic_refs_without_looping() {
    let cyclic = |extra: Value| {
        let mut spec = embedded();
        spec["components"]["schemas"]["LoopNode"] = json!({"type": "object", "properties": {"next": {"$ref": "#/components/schemas/LoopNode"}, "extra": extra}});
        spec["components"]["schemas"][REF_SCHEMA]["properties"]["loop"] =
            json!({"$ref": "#/components/schemas/LoopNode"});
        spec
    };
    let scratch = Scratch::new(&cyclic(json!({"type": "integer"})));
    std::fs::write(scratch.path("spec.json"), cyclic(json!({"type": "string"})).to_string()).expect("embedded copy");
    let out = scratch.run(&["--check"]);
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains(&format!("changed {REF_OP}: response")), "{stdout}");
}
