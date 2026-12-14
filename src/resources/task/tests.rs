#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{Cli, Commands};
use clap::Parser;
use serde_json::json;

fn parse(args: &[&str]) -> TaskAction {
    let cli = Cli::try_parse_from(["drata", "task"].iter().chain(args)).unwrap();
    let Commands::Task { action } = cli.command else {
        panic!("expected task");
    };
    action
}

#[test]
fn example_for_each_body_verb_only_with_the_flag() {
    for verb in ["create", "update", "run-action"] {
        assert!(example_if_requested(&parse(&[verb, "--example"])).is_some(), "{verb}");
    }
    assert!(example_if_requested(&parse(&["get", "1", "2"])).is_none());
    assert!(example_if_requested(&parse(&["create", "1", "--title", "t", "--due-date", "2026-01-02"])).is_none());
}

#[test]
fn create_needs_due_date() {
    let mut flags = Flags::new();
    flags.set("title", "t");
    let err = build_create(flags, None).unwrap_err();
    assert!(format!("{err:#}").contains("--due-date"));
    assert!(err.chain().any(|e| e.is::<UsageError>()));
}

#[test]
fn create_needs_title_unless_configuration_id() {
    let mut flags = Flags::new();
    flags.set("dueDate", "2026-01-02");
    assert!(format!("{:#}", build_create(flags, None).unwrap_err()).contains("--title"));
    let mut flags = Flags::new();
    flags.set("dueDate", "2026-01-02").set("configurationId", 42);
    assert_eq!(
        build_create(flags, None).unwrap(),
        json!({"dueDate": "2026-01-02", "configurationId": 42})
    );
}

#[test]
fn create_flag_overwrites_data_key() {
    let mut flags = Flags::new();
    flags.set("title", "flag");
    let body = build_create(flags, Some(r#"{"title":"data","dueDate":"2026-01-02"}"#)).unwrap();
    assert_eq!(body, json!({"title": "flag", "dueDate": "2026-01-02"}));
}

#[test]
fn update_clear_flags_send_null_and_empty_body_is_refused() {
    let TaskAction::Update {
        clear_description,
        clear_assignee_id,
        ..
    } = parse(&["update", "1", "2", "--clear-description", "--clear-assignee-id"])
    else {
        panic!("expected update");
    };
    let mut flags = Flags::new();
    flags
        .set_if("description", clear_description, Value::Null)
        .set_if("assigneeId", clear_assignee_id, Value::Null);
    assert_eq!(
        build_update(flags, None).unwrap(),
        json!({"description": null, "assigneeId": null})
    );
    let err = build_update(Flags::new(), None).unwrap_err();
    assert!(err.chain().any(|e| e.is::<UsageError>()));
}

#[test]
fn update_clear_conflicts_with_setter() {
    assert!(
        Cli::try_parse_from([
            "drata",
            "task",
            "update",
            "1",
            "2",
            "--assignee-id",
            "3",
            "--clear-assignee-id"
        ])
        .is_err()
    );
}

#[test]
fn action_body_is_the_spec_value_and_required() {
    assert_eq!(
        build_action(Some(&TaskActionKind::Uncomplete), None).unwrap(),
        json!({"action": "uncomplete"})
    );
    assert!(build_action(None, None).is_err());
    assert_eq!(
        build_action(None, Some(r#"{"action":"complete"}"#)).unwrap(),
        json!({"action": "complete"})
    );
}

#[test]
fn get_path_encodes_ids_and_expand() {
    assert_eq!(
        get_path("1", "2", &[crate::cli::TaskExpand::CreatedBy]).unwrap(),
        "/workspaces/1/tasks/2?expand%5B%5D=createdBy"
    );
    assert!(get_path("1", "0", &[]).is_err());
}
