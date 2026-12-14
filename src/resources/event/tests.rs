#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{Cli, Commands};
use clap::Parser;

fn action(argv: &[&str]) -> EventAction {
    let cli = Cli::try_parse_from(["drata", "event"].iter().chain(argv)).unwrap();
    match cli.command {
        Commands::Event { action } => action,
        other => panic!("not an event command: {other:?}"),
    }
}

#[test]
fn list_filters_use_the_spec_names() {
    let path = list_path(&action(&[
        "list",
        "--type",
        "policy_downloaded",
        "--source",
        "public_api",
        "--category",
        "POLICY",
        "--user-id",
        "3",
        "--created-at-start",
        "2026-01-01T00:00:00Z",
        "--created-at-end",
        "2026-02-01T00:00:00Z",
    ]))
    .unwrap();
    assert_eq!(
        path,
        "/events?type=POLICY_DOWNLOADED&source=PUBLIC_API&category=POLICY&userId=3\
         &createdAtStartDate=2026-01-01T00:00:00Z&createdAtEndDate=2026-02-01T00:00:00Z"
    );
}

#[test]
fn an_unknown_event_type_is_a_usage_error() {
    let err = Cli::try_parse_from(["drata", "event", "list", "--type", "NOT_AN_EVENT"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
}

#[test]
fn list_path_is_only_for_list() {
    assert!(list_path(&action(&["get", "e1"])).is_none());
    assert_eq!(list_path(&action(&["list"])).unwrap(), "/events");
}

/// Appendix C (Phase 3): `--type` takes the 17 event types the live spec added.
#[test]
fn event_type_takes_the_live_spec_additions() {
    for added in [
        "AI_RECOMMENDATION_SETTINGS_UPDATED",
        "AUDIT_DOCUMENTS_DOWNLOADED",
        "AUDIT_DOCUMENT_DELETED",
        "AUDIT_DOCUMENT_UPLOADED",
        "AUDIT_REQUEST_DCF_MAPPINGS_BULK_REJECTED",
        "AUDIT_REQUEST_DCF_MAPPING_REJECTED",
        "AUDIT_REQUEST_DCF_SUGGESTIONS_GENERATED",
        "AUTOPILOT_USER_CREATED_ROLE",
        "COMPANY_OPT_IN_DRATA_AI_BETA",
        "CONTROL_EFFECTIVENESS_WINDOW_UPDATED",
        "IDP_GROUP_ROLE_MAPPING_REMOVED",
        "POLICY_CONTROL_SUGGESTION_IGNORED",
        "THOROPASS_LOGIN_LINK_MINTED",
        "TICKET_ROUTING_CREATED",
        "TICKET_ROUTING_DELETED",
        "TICKET_ROUTING_UPDATED",
        "VENDOR_CATALOG_RECORD_MERGED",
    ] {
        let path = list_path(&action(&["list", "--type", added])).unwrap();
        assert_eq!(path, ["/events?type=", added].concat());
    }
}
