#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::VendorAction;
use serde_json::json;

#[test]
fn vendor_name_reads_name() {
    let v = json!({"id": 1, "name": "Okta"});
    assert_eq!(vendor_name(&v), "Okta");
}

#[test]
fn vendor_name_defaults_empty() {
    let v = json!({"id": 1});
    assert_eq!(vendor_name(&v), "");
}

/// The `VendorAction` `argv` (after `drata vendor`) parses to.
fn action(argv: &[&str]) -> VendorAction {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "vendor"].iter().chain(argv)).unwrap();
    let Commands::Vendor { action } = cli.command else {
        panic!("expected a vendor command");
    };
    action
}

#[test]
fn example_only_for_create_with_flag() {
    assert!(example_if_requested(&action(&["create", "--example"])).is_some());
    assert!(example_if_requested(&action(&["create", "--name", "x"])).is_none());
    assert!(example_if_requested(&action(&["list"])).is_none());
}

#[test]
fn create_example_is_the_whole_spec_body() {
    let parsed: Value = serde_json::from_str(&create_example().unwrap()).unwrap();
    let keys = parsed.as_object().unwrap();
    // Every POST /vendors body property, not a hand-written subset.
    let spec = Backend::Drata.spec().unwrap();
    let props = spec["components"]["schemas"]["VendorCreateRequestPublicV2Dto"]["properties"]
        .as_object()
        .unwrap();
    assert_eq!(keys.len(), props.len(), "{parsed}");
    for key in [
        "name",
        "type",
        "impactLevel",
        "hasPii",
        "renewalScheduleType",
        "vendorRelationshipContact",
    ] {
        assert!(keys.contains_key(key), "`{key}` missing from {parsed}");
    }
}

/// The list filters `vendor list <argv>` parses to.
fn list_filters(argv: &[&str]) -> VendorListFilters {
    let full: Vec<&str> = ["list"].iter().chain(argv).copied().collect();
    match action(&full) {
        VendorAction::List { filters, .. } => filters,
        other => panic!("expected vendor list, got {other:?}"),
    }
}

#[test]
fn vendor_list_encodes_status_filters() {
    let path = build_list_path(&list_filters(&[
        "--expand",
        "documents",
        "--status",
        "ACTIVE",
        "ON_HOLD",
        "--category",
        "CS",
        "--type",
        "SUPPLIER",
        "--vendor-type-id",
        "4",
        "5",
        "--vendor-user-id",
        "9",
        "--sub-processor",
        "true",
        "--action-required",
        "false",
        "--review-deadline-status",
        "DUE_SOON",
        "OVERDUE",
    ]));
    // Array filters repeat their bracketed key once per value (never
    // comma-joined); the booleans are scalars; expand[] comes last.
    assert_eq!(
        path,
        "/vendors?statuses%5B%5D=ACTIVE&statuses%5B%5D=ON_HOLD\
         &categories%5B%5D=CS\
         &types%5B%5D=SUPPLIER\
         &vendorTypeIds%5B%5D=4&vendorTypeIds%5B%5D=5\
         &vendorUserIds%5B%5D=9\
         &isSubProcessor=true&actionRequired=false\
         &nextReviewDeadlineStatus%5B%5D=DUE_SOON&nextReviewDeadlineStatus%5B%5D=OVERDUE\
         &expand%5B%5D=documents"
    );
}

#[test]
fn vendor_list_sends_the_scalar_filters() {
    let path = build_list_path(&list_filters(&[
        "--single-status",
        "ACTIVE",
        "--single-category",
        "HR",
        "--single-type",
        "PARTNER",
        "--risk",
        "HIGH",
        "--impact-level",
        "MINOR",
        "--renewal-date",
        "2026-06-01",
        "--renewal-schedule-type",
        "ONE_YEAR",
    ]));
    assert_eq!(
        path,
        "/vendors?status=ACTIVE&category=HR&type=PARTNER&risk=HIGH&impactLevel=MINOR\
         &renewalDate=2026-06-01&renewalScheduleType=ONE_YEAR"
    );
}

#[test]
fn vendor_list_single_status_refuses_current() {
    use crate::cli::Cli;
    use clap::Parser;
    let err = Cli::try_parse_from(["drata", "vendor", "list", "--single-status", "CURRENT"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    // `--status` (statuses[]) takes it.
    assert_eq!(
        build_list_path(&list_filters(&["--status", "CURRENT"])),
        "/vendors?statuses%5B%5D=CURRENT"
    );
}

#[test]
fn vendor_list_without_filters_is_bare() {
    assert_eq!(build_list_path(&VendorListFilters::default()), "/vendors");
}

#[test]
fn vendor_list_status_flag_is_space_separated_and_case_insensitive() {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "vendor", "list", "--status", "active", "on_hold"]).unwrap();
    let Commands::Vendor {
        action: VendorAction::List { filters, .. },
    } = cli.command
    else {
        panic!("expected vendor list");
    };
    assert_eq!(filters.status.len(), 2);
}

#[test]
fn search_query_encodes_filters_and_collects_facets() {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let cli = Cli::try_parse_from([
        "drata",
        "vendor",
        "search",
        "--q",
        "okta",
        "--status",
        "active",
        "--category",
        "security",
        "--vendor-type-id",
        "4",
        "5",
        "--risk",
        "high",
        "--impact-level",
        "major",
        "--sub-processor",
        "false",
        "--action-required",
        "true",
        "--renewal-from",
        "2026-01-01",
        "--renewal-to",
        "2026-12-31",
        "--review-deadline-status",
        "overdue",
        "--security-review-status",
        "completed",
        "--security-review-decision",
        "rejected",
        "--expand",
        "documents",
        "--renewal-schedule-type",
        "six_months",
        "--scheduled-questionnaire-status",
        "ENABLED",
        "--custom-field",
        "7=x",
        "--facet",
        "status",
        "vendorTypeId",
    ])
    .unwrap();
    let Commands::Vendor {
        action: VendorAction::Search(args),
    } = cli.command
    else {
        panic!("expected vendor search");
    };
    let (query, facets) = build_search(&args).unwrap();
    assert_eq!(
        query.finish(),
        "/vendors-search?q=okta&status%5B%5D=ACTIVE&category%5B%5D=SECURITY\
         &vendorTypeIds%5B%5D=4&vendorTypeIds%5B%5D=5&risk=HIGH&impactLevel=MAJOR\
         &isSubProcessor=false&actionRequired=true&renewalDateGte=2026-01-01&renewalDateLte=2026-12-31\
         &renewalScheduleType=SIX_MONTHS\
         &nextReviewDeadlineStatus%5B%5D=OVERDUE&securityReviewStatus%5B%5D=COMPLETED\
         &securityReviewDecision%5B%5D=REJECTED&scheduledQuestionnaireStatus%5B%5D=ENABLED\
         &expand%5B%5D=documents\
         &customFields%5B0%5D%5BcustomFieldId%5D=7&customFields%5B0%5D%5Bvalue%5D=x"
    );
    assert_eq!(facets, vec!["status", "vendorTypeId"]);
}

#[test]
fn trust_overview_and_questions_paths() {
    assert_eq!(build_trust_overview_path("3").unwrap(), "/vendors/3/trust-overview");
    assert_eq!(
        build_questions_path("3", "4").unwrap(),
        "/vendors/3/questionnaires/4/questions"
    );
}
