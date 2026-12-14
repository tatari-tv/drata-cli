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

#[test]
fn remove_many_sends_numbers_for_digits_and_strings_for_codes() {
    let body = build_remove_many(&["2".into(), "RISK-003".into()], None).unwrap();
    assert_eq!(body, json!({"riskIds": [2, "RISK-003"]}));
}

#[test]
fn remove_many_refuses_none_and_too_many() {
    assert!(build_remove_many(&[], None).is_err());
    let many: Vec<String> = (1..=301).map(|n| n.to_string()).collect();
    let err = build_remove_many(&many, None).unwrap_err();
    assert!(err.chain().any(|e| e.is::<crate::UsageError>()));
    assert!(build_remove_many(&many[..300], None).is_ok());
}

#[test]
fn remove_many_takes_data_whole() {
    let body = build_remove_many(&[], Some(r#"{"riskIds":[5]}"#)).unwrap();
    assert_eq!(body, json!({"riskIds": [5]}));
    assert!(build_remove_many(&[], Some(r#"{"riskIds":[true]}"#)).is_err());
}

#[test]
fn note_body_requires_comment() {
    assert_eq!(note::build_body(Some("c"), None).unwrap(), json!({"comment": "c"}));
    assert!(note::build_body(None, None).is_err());
}

#[test]
fn note_paths_encode_each_id() {
    assert_eq!(
        note::get_path("1", "a/b", "3", &[]).unwrap(),
        "/risk-registers/1/risks/a%2Fb/notes/3"
    );
    assert!(note::get_path("0", "2", "3", &[]).is_err());
    assert!(
        note::list_path("1", "2", &[crate::cli::RiskNoteExpand::Owner])
            .unwrap()
            .contains("owner")
    );
}

#[test]
fn library_copy_by_ids_defaults_groups_to_empty() {
    use crate::cli::RiskLibraryCopyType::CopyByIds;
    let body = library::build_copy(Some(&CopyByIds), Some(3), &["LIB-1".into()], &[], None).unwrap();
    assert_eq!(
        body,
        json!({"bulkActionType": "COPY_BY_IDS", "registerId": 3, "riskIds": ["LIB-1"], "riskGroups": []})
    );
}

#[test]
fn library_copy_requires_the_selected_list_and_the_register() {
    use crate::cli::RiskLibraryCopyType::{CopyByGroups, CopyByIds};
    let missing_register = library::build_copy(Some(&CopyByIds), None, &["x".into()], &[], None).unwrap_err();
    assert!(missing_register.to_string().contains("--register-id"));
    let missing_type = library::build_copy(None, Some(1), &["x".into()], &[], None).unwrap_err();
    assert!(missing_type.to_string().contains("--bulk-action-type"));
    let no_ids = library::build_copy(Some(&CopyByIds), Some(1), &[], &[], None).unwrap_err();
    assert!(no_ids.to_string().contains("--risk-id"));
    let no_groups = library::build_copy(Some(&CopyByGroups), Some(1), &["x".into()], &[], None).unwrap_err();
    assert!(no_groups.to_string().contains("--risk-group"));
}

#[test]
fn library_copy_refuses_an_unknown_type_from_data() {
    let err = library::build_copy(
        None,
        None,
        &[],
        &[],
        Some(r#"{"bulkActionType":"COPY_ALL","registerId":1,"riskIds":["a"],"riskGroups":[]}"#),
    )
    .unwrap_err();
    assert!(err.to_string().contains("COPY_BY_IDS"));
}

#[test]
fn library_list_path_carries_filters() {
    let path = library::list_path("1", Some("LIB-1"), Some("t"), None, &[]).unwrap();
    assert!(path.starts_with("/risk-registers/1/risk-library?"));
    assert!(path.contains("riskId=LIB-1") && path.contains("title=t"));
}

#[test]
fn category_bodies_are_checked() {
    assert_eq!(category::build_create(Some("n"), None).unwrap(), json!({"name": "n"}));
    assert!(category::build_create(None, None).is_err());
    assert_eq!(
        category::build_remove_many(&[1, 2], None).unwrap(),
        json!({"ids": [1, 2]})
    );
    assert!(category::build_remove_many(&[], None).is_err());
    let many: Vec<u64> = (1..=301).collect();
    assert!(category::build_remove_many(&many, None).is_err());
}

#[test]
fn category_list_path_carries_source() {
    assert_eq!(category::list_path(None), "/risk-categories");
    assert_eq!(
        category::list_path(Some(&crate::cli::RiskCategorySource::Custom)),
        "/risk-categories?source=CUSTOM"
    );
}
