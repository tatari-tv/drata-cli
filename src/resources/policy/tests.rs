#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{Cli, Commands};
use clap::Parser;

fn action(argv: &[&str]) -> PolicyAction {
    let cli = Cli::try_parse_from(["drata", "policy"].iter().chain(argv)).unwrap();
    match cli.command {
        Commands::Policy { action } => action,
        other => panic!("not a policy command: {other:?}"),
    }
}

fn create_args(argv: &[&str]) -> PolicyCreateArgs {
    let base = [
        "create",
        "--name",
        "n",
        "--owner-id",
        "1",
        "--description",
        "d",
        "--renewal-date",
        "2027-01-01",
    ];
    match action(&base.iter().chain(argv).copied().collect::<Vec<_>>()) {
        PolicyAction::Create(args) => *args,
        other => panic!("{other:?}"),
    }
}

fn update_args(argv: &[&str]) -> PolicyUpdateArgs {
    match action(&["update", "1"].iter().chain(argv).copied().collect::<Vec<_>>()) {
        PolicyAction::Update(args) => *args,
        other => panic!("{other:?}"),
    }
}

#[test]
fn example_only_for_create_with_flag() {
    assert!(example_if_requested(&action(&["create", "--example"])).is_some());
    assert!(example_if_requested(&action(&["create", "--name", "p"])).is_none());
    assert!(example_if_requested(&action(&["list"])).is_none());
}

#[test]
fn create_example_is_the_external_shape() {
    let example: Value = serde_json::from_str(&create_example().unwrap()).unwrap();
    assert_eq!(example["sourceType"], "EXTERNAL");
    assert!(example.get("externalFileId").is_some());
}

#[test]
fn source_type_str_roundtrips() {
    assert_eq!(source_type_str(&PolicySourceType::Uploaded), "UPLOADED");
    assert_eq!(source_type_str(&PolicySourceType::External), "EXTERNAL");
}

#[test]
fn external_create_needs_its_file_id_and_sends_json() {
    let err = build_create(&create_args(&["--source-type", "EXTERNAL"])).unwrap_err();
    assert!(err.to_string().contains("--external-file-id"), "{err}");
    let Payload::Json(body) = build_create(&create_args(&[
        "--source-type",
        "external",
        "--external-file-id",
        "5",
        "--assigned-to",
        "group",
        "--group-id",
        "3",
        "4",
        "--requires-acknowledgement",
        "true",
    ]))
    .unwrap() else {
        panic!("not JSON");
    };
    assert_eq!(body["externalFileId"], 5);
    assert_eq!(body["assignedTo"], "GROUP");
    assert_eq!(body["groupIds"], json!([3, 4]));
    assert_eq!(body["requiresAcknowledgement"], true);
}

#[test]
fn uploaded_create_needs_a_file_and_sends_multipart() {
    let err = build_create(&create_args(&["--source-type", "UPLOADED"])).unwrap_err();
    assert!(err.to_string().contains("requires --file"), "{err}");
    let Payload::Multipart(form) = build_create(&create_args(&[
        "--source-type",
        "UPLOADED",
        "--file",
        "/tmp/p.pdf",
        "--group-id",
        "3",
        "4",
        "--assigned-to",
        "GROUP",
    ]))
    .unwrap() else {
        panic!("not multipart");
    };
    assert_eq!(form.files.len(), 1);
    let groups: Vec<&str> = form
        .fields
        .iter()
        .filter(|(k, _)| k == "groupIds")
        .map(|(_, v)| v.as_str())
        .collect();
    assert_eq!(groups, ["3", "4"]);
}

#[test]
fn group_scope_needs_groups() {
    let err = build_create(&create_args(&[
        "--source-type",
        "EXTERNAL",
        "--external-file-id",
        "5",
        "--assigned-to",
        "GROUP",
    ]))
    .unwrap_err();
    assert!(err.to_string().contains("--group-id"), "{err}");
    assert!(build_update(&update_args(&["--assigned-to", "GROUP"])).is_err());
}

#[test]
fn update_clears_the_disclaimer_and_refuses_both_renewals() {
    assert_eq!(
        build_update(&update_args(&["--clear-disclaimer", "--control-id", "1", "2"])).unwrap(),
        json!({"disclaimer": null, "controlIds": [1, 2]})
    );
    let err = build_update(&update_args(&[
        "--renewal-schedule",
        "ONE_YEAR",
        "--data",
        r#"{"renewalDate": "2027-01-01"}"#,
    ]))
    .unwrap_err();
    assert!(err.to_string().contains("mutually exclusive"), "{err}");
}
