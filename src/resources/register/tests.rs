#![allow(clippy::unwrap_used)]
use super::*;

/// The `RegisterAction` `drata register <args>` parses to.
fn parse(args: &[&str]) -> RegisterAction {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "register"].iter().chain(args)).unwrap();
    let Commands::Register { action } = cli.command else {
        panic!("expected register");
    };
    action
}

#[test]
fn example_not_requested_for_list() {
    assert!(example_if_requested(&parse(&["list"])).is_none());
}

#[test]
fn example_not_requested_for_get() {
    assert!(example_if_requested(&parse(&["get", "1"])).is_none());
}

#[test]
fn example_requested_for_create_with_example_flag() {
    let result = example_if_requested(&parse(&["create", "--example"]));
    assert!(result.is_some(), "expected Some for create --example");
    let inner = result.expect("Some").expect("skeleton should not error");
    assert!(!inner.is_empty(), "skeleton should not be empty");
}

#[test]
fn example_not_requested_when_example_false() {
    assert!(example_if_requested(&parse(&["create", "--name", "test"])).is_none());
}

#[test]
fn list_path_sends_every_filter() {
    let action = parse(&[
        "list",
        "--name",
        "Ops",
        "--owner-id",
        "1",
        "2",
        "--workspace-id",
        "3",
        "--expand",
        "workspaces",
    ]);
    assert_eq!(
        list_path(&action),
        "/risk-registers?name=Ops&ownerIds%5B%5D=1&ownerIds%5B%5D=2&workspaceIds%5B%5D=3&expand%5B%5D=workspaces"
    );
    assert_eq!(list_path(&parse(&["list"])), "/risk-registers");
}

#[test]
fn clear_description_sends_null() {
    let flags = register_flags(None, None, true, &None, &None);
    assert_eq!(
        data::merge_value(None, flags).unwrap(),
        serde_json::json!({"description": null})
    );
}
