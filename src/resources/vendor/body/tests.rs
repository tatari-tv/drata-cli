#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{Cli, Commands, VendorAction};
use crate::data::merge_value;
use clap::Parser;

/// The body args of `vendor create|update <argv>`.
fn args(verb: &str, argv: &[&str]) -> VendorBodyArgs {
    let mut full = vec!["drata", "vendor", verb];
    if verb == "update" {
        full.push("1");
    }
    full.extend(argv);
    match Cli::try_parse_from(full).unwrap().command {
        Commands::Vendor {
            action: VendorAction::Create { body, .. } | VendorAction::Update { body, .. },
        } => body,
        other => panic!("not a vendor create/update: {other:?}"),
    }
}

fn body(verb: &str, op: Op, argv: &[&str]) -> Value {
    merge_value(None, flags(&args(verb, argv), op)).unwrap()
}

#[test]
fn only_given_flags_are_sent() {
    assert_eq!(body("create", Op::Create, &["--name", "Acme"]), json!({"name": "Acme"}));
}

#[test]
fn enums_lists_and_booleans_take_their_spec_spelling() {
    let got = body(
        "create",
        Op::Create,
        &[
            "--name",
            "Acme",
            "--category",
            "information_technology",
            "--impact-level",
            "major",
            "--data-accessed-or-processed-list",
            "PUBLIC",
            "CARDHOLDER_DATA",
            "--integration",
            "3",
            "4",
            "--sub-processor",
            "true",
            "--has-pii",
            "false",
            "--password-policy",
            "not_applicable",
            "--renewal-schedule-type",
            "ONE_YEAR",
        ],
    );
    assert_eq!(
        got,
        json!({
            "name": "Acme",
            "category": "INFORMATION_TECHNOLOGY",
            "impactLevel": "MAJOR",
            "dataAccessedOrProcessedList": ["PUBLIC", "CARDHOLDER_DATA"],
            "integrations": [3, 4],
            "isSubProcessor": true,
            "hasPii": false,
            "passwordPolicy": "NOT_APPLICABLE",
            "renewalScheduleType": "ONE_YEAR",
        })
    );
}

#[test]
fn contact_email_takes_each_ops_key() {
    assert_eq!(
        body("create", Op::Create, &["--contact-email", "a@b.c"]),
        json!({"contactEmail": "a@b.c"})
    );
    assert_eq!(
        body("update", Op::Update, &["--contact-email", "a@b.c"]),
        json!({"contactsEmail": "a@b.c"})
    );
    assert_eq!(
        body("update", Op::Update, &["--clear-contact-email"]),
        json!({"contactsEmail": null})
    );
}

#[test]
fn clear_flags_send_null_and_conflict_with_their_setter() {
    assert_eq!(
        body(
            "update",
            Op::Update,
            &["--clear-url", "--clear-user-id", "--clear-renewal-date"]
        ),
        json!({"url": null, "userId": null, "renewalDate": null})
    );
    let err = Cli::try_parse_from(["drata", "vendor", "update", "1", "--url", "u", "--clear-url"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
}

#[test]
fn an_enum_value_outside_the_spec_is_refused() {
    let err = Cli::try_parse_from(["drata", "vendor", "create", "--name", "x", "--risk", "EXTREME"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
}
