#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{Cli, Commands, PolicyAction};
use clap::Parser;
use serde_json::json;

fn tier_args(argv: &[&str]) -> ReviewGroupArgs {
    let cli = Cli::try_parse_from(
        ["drata", "policy", "approval-configuration", "add", "1"]
            .iter()
            .chain(argv),
    )
    .unwrap();
    match cli.command {
        Commands::Policy {
            action:
                PolicyAction::ApprovalConfiguration {
                    action: PolicyApprovalConfigurationAction::Add { tier, .. },
                },
        } => tier,
        other => panic!("{other:?}"),
    }
}

#[test]
fn run_action_body_is_exactly_action_and_reason() {
    let body = build_run_action(Some(&PolicyActionKind::RequestChanges), Some("r"), None, None).unwrap();
    assert_eq!(body.to_string(), r#"{"action":"RequestChanges","reason":"r"}"#);
}

#[test]
fn run_action_requires_the_reason_its_action_needs() {
    let err = build_run_action(Some(&PolicyActionKind::RequestChanges), None, None, None).unwrap_err();
    assert!(err.to_string().contains("--reason"), "{err}");
    let err = build_run_action(Some(&PolicyActionKind::OverrideApprove), None, None, None).unwrap_err();
    assert!(err.to_string().contains("--override-reason"), "{err}");
    assert!(build_run_action(Some(&PolicyActionKind::Publish), None, None, None).is_ok());
}

#[test]
fn run_action_data_supplies_the_action_and_flags_overwrite() {
    let body = build_run_action(
        None,
        Some("flag"),
        None,
        Some(r#"{"action":"RequestChanges","reason":"data"}"#),
    )
    .unwrap();
    assert_eq!(body, json!({"action": "RequestChanges", "reason": "flag"}));
    assert!(build_run_action(None, None, None, None).is_err());
}

#[test]
fn tier_body_needs_all_four_fields_and_a_positive_timeline() {
    let ok = tier_args(&[
        "--name",
        "n",
        "--user-id",
        "1",
        "2",
        "--consensus-rule",
        "all",
        "--timeline",
        "3",
    ]);
    assert_eq!(
        build_tier(&ok).unwrap(),
        json!({"name": "n", "userIds": [1, 2], "consensusRule": "ALL", "timeline": 3})
    );
    let missing = tier_args(&["--name", "n"]);
    assert!(build_tier(&missing).unwrap_err().to_string().contains("--user-id"));
    let zero = tier_args(&[
        "--name",
        "n",
        "--user-id",
        "1",
        "--consensus-rule",
        "ALL",
        "--timeline",
        "0",
    ]);
    assert!(build_tier(&zero).unwrap_err().to_string().contains("--timeline"));
}

#[test]
fn owner_body_takes_the_positional_or_data() {
    assert_eq!(build_owner(Some(5), None).unwrap().to_string(), r#"{"userId":5}"#);
    assert_eq!(
        build_owner(None, Some(r#"{"userId":7}"#)).unwrap(),
        json!({"userId": 7})
    );
    assert!(build_owner(None, None).is_err());
}

#[test]
fn examples_parse_as_bodies() {
    for text in [
        run_action_example().unwrap(),
        approval_example(true).unwrap(),
        approval_example(false).unwrap(),
        owner_example().unwrap(),
    ] {
        assert!(serde_json::from_str::<Value>(&text).unwrap().is_object());
    }
    assert!(!run_action_example().unwrap().contains("reason"));
}
