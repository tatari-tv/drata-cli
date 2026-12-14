#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{RiskAction, RiskStatus};
use serde_json::json;

/// The `RiskAction` `drata risk <args>` parses to.
fn parse(args: &[&str]) -> RiskAction {
    use crate::cli::{Cli, Commands};
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "risk"].iter().chain(args)).unwrap();
    let Commands::Risk { action } = cli.command else {
        panic!("expected risk");
    };
    action
}

#[test]
fn example_only_for_create_with_flag() {
    assert!(example_if_requested(&parse(&["create", "--example"])).is_some());
    assert!(example_if_requested(&parse(&["create", "1", "--title", "t"])).is_none());
    assert!(example_if_requested(&parse(&["list", "1"])).is_none());
}

#[test]
fn body_flags_send_id_objects_and_nulls() {
    let RiskAction::Update { body, .. } = parse(&[
        "update",
        "1",
        "2",
        "--treatment-plan",
        "MITIGATE",
        "--owner-id",
        "3",
        "4",
        "--control-id",
        "7",
        "--clear-identified-at",
    ]) else {
        panic!("expected update");
    };
    let body = data::merge_value(None, body_flags(&body)).unwrap();
    assert_eq!(
        body,
        json!({
            "treatmentPlan": "MITIGATE",
            "identifiedAt": null,
            "owners": [{"id": 3}, {"id": 4}],
            "controls": [{"id": 7}],
        })
    );
}

#[test]
fn list_path_sends_every_filter() {
    let action = parse(&[
        "list",
        "1",
        "--title",
        "pw",
        "--status",
        "active",
        "--min-score",
        "5",
        "--max-score",
        "25",
        "--vendor-id",
        "8",
    ]);
    let (path, _) = list_path(&action).unwrap();
    assert_eq!(
        path,
        "/risk-registers/1/risks?title=pw&status=ACTIVE&minScore=5&maxScore=25&vendorId=8"
    );
    assert!(list_path(&parse(&["get", "1", "2"])).is_err());
}

#[test]
fn list_scores_outside_one_to_twenty_five_are_refused() {
    use crate::cli::Cli;
    use clap::Parser;
    for bad in ["0", "26"] {
        assert!(Cli::try_parse_from(["drata", "risk", "list", "1", "--min-score", bad]).is_err());
    }
}

fn search_args() -> RiskSearchArgs {
    RiskSearchArgs {
        list: Default::default(),
        register_id: None,
        risk_register_ids: vec![],
        q: None,
        status: vec![],
        treatment_plan: vec![],
        kinds: vec![],
        inherent_score_gte: None,
        inherent_score_lte: None,
        residual_score_gte: None,
        residual_score_lte: None,
        categories: vec![],
        controls: vec![],
        owner_emails: vec![],
        reviewer_emails: vec![],
        vendor_names: vec![],
        vendor_linked: false,
        anticipated_completion_date_gte: None,
        anticipated_completion_date_lte: None,
        completed_date_gte: None,
        completed_date_lte: None,
        custom_field: vec![],
        custom_range_field: vec![],
        expand: vec![],
        facet: vec![],
    }
}

#[test]
fn search_path_spans_registers_unless_one_is_named() {
    let (q, facets) = build_search(&search_args()).unwrap();
    assert_eq!(q.finish(), "/risks-search");
    assert!(facets.is_empty());
    let mut a = search_args();
    a.register_id = Some("7".into());
    assert_eq!(build_search(&a).unwrap().0.finish(), "/risk-registers/7/risks-search");
}

#[test]
fn search_path_encodes_arrays_scores_and_expand() {
    let mut a = search_args();
    a.q = Some("a b".into());
    a.status = vec![RiskStatus::Active, RiskStatus::Closed];
    a.residual_score_gte = Some(5.0);
    a.expand = vec![crate::cli::RiskExpand::CustomFields];
    a.vendor_names = vec!["Okta".into()];
    let path = build_search(&a).unwrap().0.finish();
    assert_eq!(
        path,
        "/risks-search?q=a%20b&status%5B%5D=ACTIVE&status%5B%5D=CLOSED&residualScoreGte=5&vendorNames%5B%5D=Okta&expand%5B%5D=customFields"
    );
}

#[test]
fn search_sends_vendor_linked_dates_and_custom_fields() {
    let mut a = search_args();
    a.vendor_linked = true;
    a.completed_date_lte = Some("2026-01-02T00:00:00Z".into());
    a.custom_field = vec!["42=Fin".into()];
    a.custom_range_field = vec!["Score=..9".into()];
    assert_eq!(
        build_search(&a).unwrap().0.finish(),
        "/risks-search?vendorLinked=true&completedDateLte=2026-01-02T00:00:00Z\
         &customFields%5B0%5D%5BcustomFieldId%5D=42&customFields%5B0%5D%5Bvalue%5D=Fin\
         &customRangeFields%5B0%5D%5Bname%5D=Score&customRangeFields%5B0%5D%5Blte%5D=9"
    );
}

#[test]
fn search_across_chosen_registers_sends_each_register_id() {
    let mut a = search_args();
    a.risk_register_ids = vec![3, 9];
    assert_eq!(
        build_search(&a).unwrap().0.finish(),
        "/risks-search?riskRegisterId%5B%5D=3&riskRegisterId%5B%5D=9"
    );
}

#[test]
fn search_facets_use_camel_case_wire_names() {
    let mut a = search_args();
    a.facet = vec![RiskSearchFacet::TreatmentPlan, RiskSearchFacet::RiskRegisterId];
    assert_eq!(build_search(&a).unwrap().1, vec!["treatmentPlan", "riskRegisterId"]);
}

#[test]
fn register_facet_is_rejected_inside_one_register() {
    let mut a = search_args();
    a.register_id = Some("1".into());
    a.facet = vec![RiskSearchFacet::RiskRegisterId];
    assert!(build_search(&a).is_err());
}

#[test]
fn ticket_create_example_resolves_without_ids() {
    use crate::cli::{RiskTicketAction, TicketCreateArgs};
    let action = RiskAction::Ticket {
        action: RiskTicketAction::Create {
            register_id: None,
            risk_id: None,
            args: TicketCreateArgs {
                connection_id: None,
                project_id: None,
                issue_type_id: None,
                list_id: None,
                team_id: None,
                fields: vec![],
                use_rich_content: false,
                data: None,
                example: true,
            },
        },
    };
    assert!(example_if_requested(&action).is_some());
}
