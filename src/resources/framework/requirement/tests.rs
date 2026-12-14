#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{Cli, Commands, FrameworkAction};
use clap::Parser;

fn parse(args: &[&str]) -> FrameworkRequirementAction {
    let cli = Cli::try_parse_from(["drata", "framework", "requirement"].iter().chain(args)).unwrap();
    let Commands::Framework {
        action: FrameworkAction::Requirement { action },
    } = cli.command
    else {
        panic!("expected framework requirement");
    };
    action
}

fn flags_of(action: &FrameworkRequirementAction) -> (RequirementBodyArgs, Option<Vec<u64>>) {
    match action {
        FrameworkRequirementAction::Create { body, control_id, .. }
        | FrameworkRequirementAction::Update { body, control_id, .. } => (body.clone(), control_id.clone()),
        _ => panic!("no body flags"),
    }
}

#[test]
fn example_for_each_body_verb_only_with_the_flag() {
    for verb in ["create", "update", "update-legacy"] {
        assert!(example_if_requested(&parse(&[verb, "--example"])).is_some(), "{verb}");
    }
    assert!(example_if_requested(&parse(&["controls", "1", "2", "3"])).is_none());
}

#[test]
fn create_wraps_flags_in_one_item() {
    let action = parse(&[
        "create",
        "1",
        "2",
        "--code",
        "A.1",
        "--name",
        "n",
        "--control-id",
        "5",
        "6",
    ]);
    let (body, ids) = flags_of(&action);
    assert_eq!(
        build_create(&body, &ids, None).unwrap(),
        json!({"data": [{"code": "A.1", "name": "n", "controlIds": [5, 6]}]})
    );
}

#[test]
fn create_without_name_is_a_usage_error() {
    let action = parse(&["create", "1", "2", "--code", "A.1"]);
    let (body, ids) = flags_of(&action);
    let err = build_create(&body, &ids, None).unwrap_err();
    assert!(format!("{err:#}").contains("--name"));
    assert!(err.chain().any(|e| e.is::<UsageError>()));
}

#[test]
fn create_data_is_taken_whole_and_checked_per_item() {
    let none = RequirementBodyArgs::default();
    let ok = r#"{"data":[{"code":"a","name":"n"},{"code":"b","name":"m"}]}"#;
    assert_eq!(
        build_create(&none, &None, Some(ok)).unwrap()["data"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let bad = r#"{"data":[{"code":"a","name":"n"},{"code":"b"}]}"#;
    assert!(build_create(&none, &None, Some(bad)).is_err());
    assert!(build_create(&none, &None, Some(r#"{"data":[]}"#)).is_err());
}

#[test]
fn create_flags_conflict_with_data() {
    assert!(
        Cli::try_parse_from([
            "drata",
            "framework",
            "requirement",
            "create",
            "1",
            "2",
            "--code",
            "c",
            "--data",
            "{}"
        ])
        .is_err()
    );
}

#[test]
fn update_empty_control_id_clears_and_nothing_to_change_is_refused() {
    let action = parse(&["update", "1", "2", "3", "--control-id"]);
    let (body, ids) = flags_of(&action);
    assert_eq!(build_update(&body, &ids, None).unwrap(), json!({"controlIds": []}));
    let err = build_update(&RequirementBodyArgs::default(), &None, None).unwrap_err();
    assert!(err.chain().any(|e| e.is::<UsageError>()));
}

#[test]
fn legacy_needs_custom_fields() {
    assert_eq!(
        build_legacy(Some(r#"{"customFields":[{"id":1,"value":"v"}]}"#)).unwrap()["customFields"][0]["id"],
        1
    );
    assert!(build_legacy(None).is_err());
    assert!(build_legacy(Some("{}")).is_err());
}

#[test]
fn list_takes_the_iso270172026_tag() {
    let FrameworkRequirementAction::List { framework_tag, .. } =
        parse(&["list", "1", "--framework-tag", "ISO270172026", "iso27001"])
    else {
        panic!("expected list");
    };
    assert_eq!(framework_tag.len(), 2);
    assert_eq!(wire_name(&framework_tag[0]), "ISO270172026");
}

#[test]
fn controls_path_nests_framework_and_requirement() {
    assert_eq!(
        controls_path("1", "2", "3").unwrap(),
        "/workspaces/1/frameworks/2/requirements/3/controls"
    );
    assert!(controls_path("1", "2", "x").is_err());
}
