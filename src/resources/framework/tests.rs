#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::FrameworkAction;

/// The `FrameworkAction` `drata framework <args>` parses to.
fn parse(args: &[&str]) -> FrameworkAction {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "framework"].iter().chain(args)).unwrap();
    let Commands::Framework { action } = cli.command else {
        panic!("expected framework");
    };
    action
}

#[test]
fn example_only_for_create_with_flag() {
    assert!(example_if_requested(&parse(&["create", "--example"])).is_some());
    assert!(example_if_requested(&parse(&["create", "w1", "--name", "SOC2"])).is_none());
    assert!(example_if_requested(&parse(&["list", "w1"])).is_none());
}

#[test]
fn update_sends_short_name() {
    let FrameworkAction::Update { body, .. } = parse(&["update", "1", "2", "--short-name", "S2"]) else {
        panic!("expected update");
    };
    let body = data::merge_value(None, body_flags(&body)).unwrap();
    assert_eq!(body, serde_json::json!({"shortName": "S2"}));
}

#[test]
fn requirement_controls_path_nests_framework_and_requirement() {
    assert_eq!(
        requirement_controls_path("1", "2", "3").unwrap(),
        "/workspaces/1/frameworks/2/requirements/3/controls"
    );
}
