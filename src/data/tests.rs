#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;
use std::io::Write;

fn body_file(contents: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("body.json");
    let mut f = std::fs::File::create(&path).unwrap();
    write!(f, "{contents}").unwrap();
    let arg = format!("@{}", path.display());
    (dir, arg)
}

#[test]
fn read_data_parses_inline_json() {
    let v = read_data(r#"{"name":"x"}"#, DataSource::Any).unwrap();
    assert_eq!(v["name"], "x");
}

#[test]
fn read_data_rejects_invalid_json() {
    let err = read_data("not json", DataSource::Any).unwrap_err();
    assert!(err.to_string().contains("not valid JSON"));
}

#[test]
fn read_data_reads_from_at_file() {
    let (dir, arg) = body_file(r#"{"k":42}"#);
    let v = read_data(&arg, DataSource::Any).unwrap();
    assert_eq!(v["k"], 42);
    drop(dir);
}

#[test]
fn read_data_missing_file_errors() {
    let err = read_data("@/no/such/file.json", DataSource::Any).unwrap_err();
    assert!(err.to_string().contains("Failed to read --data file"));
}

#[test]
fn file_or_stdin_only_rejects_inline_json() {
    let err = read_data(r#"{"secretAccessKey":"x"}"#, DataSource::FileOrStdinOnly).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("only @file or -"), "{msg}");
    assert!(
        !msg.contains("secretAccessKey"),
        "the rejected body must not be echoed: {msg}"
    );
}

#[test]
fn file_or_stdin_only_reads_at_file() {
    let (dir, arg) = body_file(r#"{"k":1}"#);
    let v = read_data(&arg, DataSource::FileOrStdinOnly).unwrap();
    assert_eq!(v["k"], 1);
    drop(dir);
}

fn flags(pairs: &[(&str, Value)]) -> Flags {
    let mut f = Flags::new();
    for (k, v) in pairs {
        f.set(k, v.clone());
    }
    f
}

#[test]
fn merge_without_data_is_the_flags() {
    let body = merge(None, DataSource::Any, flags(&[("name", json!("n"))])).unwrap();
    assert_eq!(body, json!({"name": "n"}));
}

#[test]
fn merge_flags_overwrite_data_keys() {
    let body = merge(
        Some(r#"{"name": "from-data", "url": "u"}"#),
        DataSource::Any,
        flags(&[("name", json!("from-flag"))]),
    )
    .unwrap();
    assert_eq!(body, json!({"name": "from-flag", "url": "u"}));
}

#[test]
fn merge_keeps_an_explicit_null_from_data() {
    let body = merge(Some(r#"{"description": null}"#), DataSource::Any, Flags::new()).unwrap();
    assert_eq!(body, json!({"description": null}));
}

#[test]
fn merge_skips_flags_not_given() {
    let mut f = Flags::new();
    f.set_opt::<String>("name", None).set_if("archived", false, true);
    let body = merge(Some(r#"{"name": "kept"}"#), DataSource::Any, f).unwrap();
    assert_eq!(body, json!({"name": "kept"}));
}

#[test]
fn merge_takes_an_array_whole_but_refuses_flags_with_it() {
    assert_eq!(
        merge(Some("[1, 2]"), DataSource::Any, Flags::new()).unwrap(),
        json!([1, 2])
    );
    let err = merge(Some("[1]"), DataSource::Any, flags(&[("k", json!(1))])).unwrap_err();
    assert!(err.to_string().contains("not a JSON object"), "{err}");
}

#[test]
fn merge_honors_file_or_stdin_only() {
    let err = merge(Some("{}"), DataSource::FileOrStdinOnly, Flags::new()).unwrap_err();
    assert!(err.to_string().contains("@file"), "{err}");
}

#[test]
fn require_names_the_flag_and_the_key() {
    assert!(require(&json!({"name": "n"}), "name", "--name").is_ok());
    for body in [json!({}), json!({"name": null})] {
        let err = require(&body, "name", "--name").unwrap_err().to_string();
        assert!(err.contains("--name") && err.contains("`name`"), "{err}");
    }
}

#[test]
fn require_any_refuses_an_empty_object() {
    assert!(require_any(&json!({"a": 1}), "--a").is_ok());
    assert!(require_any(&json!({}), "--a").unwrap_err().to_string().contains("--a"));
}
