#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{Cli, Commands};
use clap::Parser;
use serde_json::json;

fn action(argv: &[&str]) -> EvidenceAction {
    let cli = Cli::try_parse_from(["drata", "evidence"].iter().chain(argv)).unwrap();
    match cli.command {
        Commands::Evidence { action } => action,
        other => panic!("not an evidence command: {other:?}"),
    }
}

#[test]
fn example_only_for_create_with_flag() {
    assert!(example_if_requested(&action(&["create", "--example"])).is_some());
    assert!(example_if_requested(&action(&["create", "w1", "--name", "e"])).is_none());
    assert!(example_if_requested(&action(&["list", "1"])).is_none());
}

#[test]
fn renewal_schedule_type_str_roundtrips() {
    assert_eq!(renewal_schedule_type_str(&RenewalScheduleType::OneMonth), "ONE_MONTH");
    assert_eq!(renewal_schedule_type_str(&RenewalScheduleType::OneYear), "ONE_YEAR");
    assert_eq!(renewal_schedule_type_str(&RenewalScheduleType::None), "NONE");
    assert_eq!(renewal_schedule_type_str(&RenewalScheduleType::Custom), "CUSTOM");
}

fn parse(args: &[&str]) -> Result<crate::cli::Cli, clap::Error> {
    crate::cli::Cli::try_parse_from(["drata", "evidence", "create", "1", "--name", "n"].iter().chain(args))
}

#[test]
fn evidence_create_file_key_requires_owner_and_filed_at() {
    // --file-key alone, or missing any one of its three companions, is a clap usage error.
    let err = parse(&["--file-key", "k"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
    for missing in ["--owner-id", "--filed-at", "--renewal-schedule-type"] {
        let mut args = vec![
            "--file-key",
            "k",
            "--owner-id",
            "7",
            "--filed-at",
            "2026-11-01",
            "--renewal-schedule-type",
            "ONE_YEAR",
        ];
        let at = args.iter().position(|a| *a == missing).unwrap();
        args.drain(at..at + 2);
        let err = parse(&args).unwrap_err();
        assert_eq!(
            err.kind(),
            clap::error::ErrorKind::MissingRequiredArgument,
            "without {missing}"
        );
        assert!(err.to_string().contains(missing), "{err}");
    }
}

#[test]
fn evidence_create_file_and_file_key_conflict() {
    let err = parse(&[
        "--file",
        "/dev/null",
        "--file-key",
        "k",
        "--owner-id",
        "7",
        "--filed-at",
        "2026-11-01",
        "--renewal-schedule-type",
        "ONE_YEAR",
    ])
    .unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
}

#[test]
fn an_artifact_source_needs_its_companions_on_the_merged_body() {
    let body = json!({"name": "n", "url": "https://x"});
    let err = check_body(&body, false, Mode::Create).unwrap_err();
    assert!(err.to_string().contains("--filed-at"), "{err}");
    let full = json!({"name": "n", "url": "https://x", "filedAt": "2026-01-01", "renewalScheduleType": "ONE_YEAR", "ownerId": 7});
    check_body(&full, false, Mode::Create).unwrap();
    // Update needs no owner (the item may already have one).
    let update = json!({"ticketUrl": "https://t", "filedAt": "2026-01-01", "renewalScheduleType": "ONE_YEAR"});
    check_body(&update, false, Mode::Update).unwrap();
    // The multipart file part is a source too.
    let err = check_body(&json!({}), true, Mode::Update).unwrap_err();
    assert!(err.to_string().contains("--file adds an artifact"), "{err}");
}

#[test]
fn custom_renewal_needs_a_date_and_sources_are_exclusive() {
    let err = check_body(
        &json!({"name": "n", "renewalScheduleType": "CUSTOM"}),
        false,
        Mode::Create,
    )
    .unwrap_err();
    assert!(err.to_string().contains("--renewal-date"), "{err}");
    check_body(
        &json!({"name": "n", "renewalScheduleType": "CUSTOM", "renewalDate": "2027-01-01"}),
        false,
        Mode::Create,
    )
    .unwrap();
    let err = check_body(&json!({"name": "n", "url": "u", "fileKey": "k"}), false, Mode::Create).unwrap_err();
    assert!(err.to_string().contains("one artifact source"), "{err}");
}

#[test]
fn file_payload_carries_the_flags_as_fields() {
    let mut flags = Flags::new();
    flags
        .set("name", "n")
        .set("filedAt", "2026-11-01")
        .set("ownerId", 7)
        .set("renewalScheduleType", "SIX_MONTHS")
        .set("controlIds", vec![1, 2]);
    let Payload::Multipart(form) =
        build_payload(flags, Some(std::path::Path::new("/tmp/a.pdf")), None, Mode::Create).unwrap()
    else {
        panic!("not multipart");
    };
    let get = |k: &str| form.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(form.files.len(), 1);
    assert_eq!(get("filedAt"), Some("2026-11-01"));
    assert_eq!(get("ownerId"), Some("7"));
    assert_eq!(get("renewalScheduleType"), Some("SIX_MONTHS"));
    assert_eq!(form.fields.iter().filter(|(n, _)| n == "controlIds").count(), 2);
}

#[test]
fn create_example_is_a_sendable_body() {
    let example: Value = serde_json::from_str(&create_example().unwrap()).unwrap();
    assert!(example.get("url").is_some());
    check_body(&example, false, Mode::Create).unwrap();
}
