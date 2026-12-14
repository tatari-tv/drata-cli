#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::ControlAction;
use serde_json::json;

/// The `ControlAction` `drata control <args>` parses to.
fn parse(args: &[&str]) -> ControlAction {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "control"].iter().chain(args)).unwrap();
    let Commands::Control { action } = cli.command else {
        panic!("expected control");
    };
    action
}

#[test]
fn example_only_for_create_with_flag() {
    assert!(example_if_requested(&parse(&["create", "--example"])).is_some());
    assert!(example_if_requested(&parse(&["create", "w1", "--name", "ctrl"])).is_none());
    assert!(example_if_requested(&parse(&["list", "w1"])).is_none());
}

/// `build_create_body` from flags alone, no `--data`.
fn create_body(
    name: &str,
    description: &str,
    code: &str,
    question: Option<&str>,
    activity: Option<&str>,
    meta: &str,
    files: &str,
) -> Result<Value> {
    let body = ControlBodyArgs {
        name: Some(name.to_string()),
        description: Some(description.to_string()),
        code: Some(code.to_string()),
        question: question.map(str::to_string),
        activity: activity.map(str::to_string),
        ..Default::default()
    };
    let flags = create_flags(&body, Some(meta), Some(files))?;
    build_create_body(flags, None)
}

#[test]
fn control_create_body_has_evidence_fields() {
    let body = create_body("n", "d", "C-1", None, Some("act"), "[]", "[]").unwrap();
    // Both are spec-required string fields whose content is a JSON array.
    assert_eq!(body["externalEvidenceMetadata"], json!("[]"));
    assert_eq!(body["base64Files"], json!("[]"));
    assert_eq!(body["name"], json!("n"));
    assert_eq!(body["code"], json!("C-1"));
    assert_eq!(body["activity"], json!("act"));
    assert!(body.get("question").is_none());
}

#[test]
fn control_create_body_sends_evidence_arrays_verbatim_as_strings() {
    let meta = r#"[{"filename":"a.pdf","name":"A"}]"#;
    let body = create_body("n", "d", "C-1", None, None, meta, "[]").unwrap();
    assert_eq!(body["externalEvidenceMetadata"], json!(meta));
}

#[test]
fn control_create_body_rejects_non_array_evidence() {
    let err = create_body("n", "d", "C-1", None, None, "{}", "[]").unwrap_err();
    assert!(err.to_string().contains("--external-evidence-metadata"), "{err}");
    let err = create_body("n", "d", "C-1", None, None, "[]", "not json").unwrap_err();
    assert!(err.to_string().contains("--base64-files"), "{err}");
}

#[test]
fn control_create_evidence_defaults_never_overwrite_data() {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    // clap carries no default, so an evidence value in --data is not overwritten.
    let cli = Cli::try_parse_from(["drata", "control", "create", "1", "--name", "n"]).unwrap();
    let Commands::Control {
        action:
            ControlAction::Create {
                external_evidence_metadata,
                base64_files,
                ..
            },
    } = cli.command
    else {
        panic!("expected control create");
    };
    assert_eq!(external_evidence_metadata, None);
    assert_eq!(base64_files, None);
    // Absent from flags and --data: the spec-required fields default to "[]".
    let body = ControlBodyArgs {
        name: Some("n".into()),
        description: Some("d".into()),
        code: Some("C-1".into()),
        ..Default::default()
    };
    let flags = create_flags(&body, None, None).unwrap();
    let body = build_create_body(flags.clone(), None).unwrap();
    assert_eq!(body["externalEvidenceMetadata"], json!("[]"));
    assert_eq!(body["base64Files"], json!("[]"));
    // Given in --data: kept.
    let body = build_create_body(flags, Some(r#"{"base64Files": "[{\"base64File\": \"x\"}]"}"#)).unwrap();
    assert_eq!(body["base64Files"], json!(r#"[{"base64File": "x"}]"#));
    assert_eq!(body["externalEvidenceMetadata"], json!("[]"));
}

#[test]
fn control_list_path_encodes_every_filter() {
    let ControlAction::List { filters, expand, .. } = parse(&[
        "list",
        "1",
        "--required-approvals",
        "NEEDS_APPROVAL",
        "--monitored",
        "true",
        "--ticket-status",
        "IN_PROGRESS",
        "--policy-id",
        "4",
        "--archived",
        "false",
        "--expand",
        "owners",
    ]) else {
        panic!("expected list");
    };
    assert_eq!(
        build_list_path("1", &filters, &expand).unwrap(),
        "/workspaces/1/controls?isMonitored=true&ticketStatus=IN_PROGRESS&policyId=4&isArchived=false\
         &requiredApprovals=NEEDS_APPROVAL&expand%5B%5D=owners"
    );
    assert_eq!(
        build_list_path("1", &ControlFilters::default(), &[]).unwrap(),
        "/workspaces/1/controls"
    );
}

#[test]
fn body_flags_send_id_lists_only_when_given() {
    let ControlAction::Update { body, .. } = parse(&["update", "1", "2", "--report-id", "3", "4", "--owner-id", "9"])
    else {
        panic!("expected update");
    };
    let body = data::merge_value(None, body_flags(&body)).unwrap();
    assert_eq!(body, json!({"reportIds": [3, 4], "ownersIds": [9]}));
}

#[test]
fn create_example_is_a_sendable_body() {
    let example: Value = serde_json::from_str(&create_example().unwrap()).unwrap();
    assert!(example.get("externalEvidence").is_none());
    for key in ["base64Files", "externalEvidenceMetadata"] {
        let text = example[key].as_str().unwrap_or_else(|| panic!("{key} is a string"));
        assert!(serde_json::from_str::<Value>(text).unwrap().is_array(), "{key}");
    }
}

#[test]
fn run_action_out_of_scope_needs_a_rationale_as_a_usage_error() {
    use crate::cli::ControlActionKind;
    let err = action::build_run_action(Some(&ControlActionKind::MarkOutOfScope), None, None).unwrap_err();
    assert!(err.to_string().contains("--rationale"), "{err}");
    assert_eq!(crate::exit_code(&err), 2);
    let ok = action::build_run_action(Some(&ControlActionKind::MarkOutOfScope), Some("r"), None).unwrap();
    assert_eq!(ok, json!({"action": "markOutOfScope", "rationale": "r"}));
}

#[test]
fn run_action_in_scope_sends_only_the_action_and_data_can_stand_in() {
    use crate::cli::ControlActionKind;
    let body = action::build_run_action(Some(&ControlActionKind::MarkInScope), None, None).unwrap();
    assert_eq!(body, json!({"action": "markInScope"}));
    let from_data = action::build_run_action(None, None, Some(r#"{"action":"markOutOfScope"}"#)).unwrap_err();
    assert!(from_data.to_string().contains("--rationale"));
    assert!(action::build_run_action(None, None, None).is_err());
}

#[test]
fn run_action_accepts_the_kebab_spelling() {
    let ControlAction::RunAction { action, .. } = parse(&["run-action", "1", "2", "--action", "mark-in-scope"]) else {
        panic!("expected run-action");
    };
    assert!(matches!(action, Some(crate::cli::ControlActionKind::MarkInScope)));
}

#[test]
fn reset_and_owner_bodies_require_their_ids() {
    assert_eq!(
        action::build_reset(&[2, 3], None).unwrap(),
        json!({"controlIds": [2, 3]})
    );
    assert!(action::build_reset(&[], None).is_err());
    assert_eq!(owner::build_set(&[3], None).unwrap(), json!({"ownerUserIds": [3]}));
    assert!(owner::build_set(&[], None).is_err());
    assert_eq!(owner::build_add(Some(3), None).unwrap(), json!({"ownerId": 3}));
    assert!(owner::build_add(None, None).is_err());
}

#[test]
fn note_body_needs_a_comment_and_paths_carry_the_filters() {
    assert_eq!(note::build_body(Some("hi"), None).unwrap(), json!({"comment": "hi"}));
    assert!(note::build_body(None, None).is_err());
    assert_eq!(
        note::list_path("1", "2", &["a".to_string()], &[crate::cli::ControlNoteExpand::Owner]).unwrap(),
        "/workspaces/1/controls/2/notes?excludeIds=a&expand%5B%5D=owner"
    );
    assert_eq!(
        owner::list_path("1", "2", Some("soc2"), &[3, 4], &[5]).unwrap(),
        "/workspaces/1/controls/2/owners?frameworkSlug=soc2&includeUserIds%5B%5D=3&includeUserIds%5B%5D=4&excludeUserIds=5"
    );
}
