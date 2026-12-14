#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn body_is_the_name_flag() {
    assert_eq!(build_body(Some("SaaS"), None).unwrap(), json!({"name": "SaaS"}));
}

#[test]
fn body_without_a_name_is_an_error_naming_the_flag() {
    let err = build_body(None, Some(r#"{"other":1}"#)).unwrap_err().to_string();
    assert!(err.contains("--name"), "{err}");
}

#[test]
fn body_flag_overwrites_data_key() {
    assert_eq!(
        build_body(Some("new"), Some(r#"{"name":"old"}"#)).unwrap(),
        json!({"name": "new"})
    );
}

#[test]
fn stats_path_sends_every_scope_and_archived_only_when_asked() {
    assert_eq!(
        stats_path(&[VendorStatsExpand::Status, VendorStatsExpand::HasPii], false),
        "/vendors-stats?expand%5B%5D=status&expand%5B%5D=hasPii"
    );
    assert_eq!(
        stats_path(&[VendorStatsExpand::Risk], true),
        "/vendors-stats?expand%5B%5D=risk&includeArchived=true"
    );
}

#[test]
fn examples_only_for_create_and_update_with_the_flag() {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let parse = |args: &[&str]| {
        let cli = Cli::try_parse_from(["drata", "vendor-type"].iter().chain(args)).unwrap();
        let Commands::VendorType { action } = cli.command else {
            panic!("expected vendor-type");
        };
        action
    };
    assert!(example_if_requested(&parse(&["create", "--example"])).is_some());
    assert!(example_if_requested(&parse(&["update", "--example"])).is_some());
    assert!(example_if_requested(&parse(&["create", "--name", "n"])).is_none());
    assert!(example_if_requested(&parse(&["remove", "1"])).is_none());
}
