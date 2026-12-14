#![allow(clippy::unwrap_used)]
use super::*;

fn args() -> TicketCreateArgs {
    TicketCreateArgs {
        connection_id: Some(3),
        project_id: None,
        issue_type_id: None,
        list_id: None,
        team_id: None,
        fields: vec!["summary".into(), "string".into(), "Fix it".into()],
        use_rich_content: false,
        data: None,
        example: false,
    }
}

#[test]
fn parent_paths_are_distinct() {
    assert_eq!(control_parent("1", "2").unwrap(), "/workspaces/1/controls/2");
    assert_eq!(risk_parent("1", "2").unwrap(), "/risk-registers/1/risks/2");
    assert_eq!(monitor_parent("1", "2").unwrap(), "/workspaces/1/monitoring-tests/2");
}

#[test]
fn list_path_adds_is_done_only_when_set() {
    assert_eq!(build_list_path("/p", None), "/p/tickets");
    assert_eq!(build_list_path("/p", Some(true)), "/p/tickets?isDone=true");
    assert_eq!(build_list_path("/p", Some(false)), "/p/tickets?isDone=false");
}

#[test]
fn link_body_is_ticket_url() {
    assert_eq!(
        build_link_body("https://x.test/T-1"),
        json!({"ticketUrl": "https://x.test/T-1"})
    );
}

#[test]
fn link_goes_to_ticket_links_and_create_to_tickets() {
    assert_eq!(links_path("/p"), "/p/ticket-links");
    assert_eq!(tickets_path("/p"), "/p/tickets");
}

#[test]
fn ticket_path_keeps_external_ticket_ids_one_segment() {
    assert_eq!(ticket_path("/p", "9"), "/p/tickets/9");
    assert_eq!(
        ticket_path("/p", "externalTicketId:ENG-42"),
        "/p/tickets/externalTicketId:ENG-42"
    );
    assert_eq!(ticket_path("/p", "a/b?c"), "/p/tickets/a%2Fb%3Fc");
}

#[test]
fn create_body_has_required_fields_and_only_set_options() {
    let body = build_create_body(&args()).unwrap();
    assert_eq!(
        body,
        json!({"connectionId": 3, "fields": [{"field": "summary", "type": "string", "value": "Fix it"}]})
    );
}

#[test]
fn create_body_carries_every_option() {
    let mut a = args();
    a.project_id = Some("P".into());
    a.issue_type_id = Some("I".into());
    a.list_id = Some("L".into());
    a.team_id = Some("T".into());
    a.use_rich_content = true;
    a.fields.extend(["due".into(), "date".into(), "2026-12-01".into()]);
    let body = build_create_body(&a).unwrap();
    assert_eq!(body["projectId"], json!("P"));
    assert_eq!(body["issueTypeId"], json!("I"));
    assert_eq!(body["listId"], json!("L"));
    assert_eq!(body["teamId"], json!("T"));
    assert_eq!(body["useRichContent"], json!(true));
    assert_eq!(body["fields"].as_array().unwrap().len(), 2);
}

#[test]
fn create_body_requires_connection_id_and_a_field() {
    let mut a = args();
    a.connection_id = None;
    assert!(build_create_body(&a).is_err());
    let mut a = args();
    a.fields.clear();
    assert!(build_create_body(&a).is_err());
}

#[test]
fn create_body_rejects_unknown_field_type() {
    let mut a = args();
    a.fields = vec!["summary".into(), "bogus".into(), "x".into()];
    let err = build_create_body(&a).unwrap_err().to_string();
    assert!(err.contains("bogus"), "{err}");
}

#[test]
fn create_example_only_with_flag() {
    let mut a = args();
    assert!(create_example(&a, RISK_CREATE_SPEC_PATH).is_none());
    a.example = true;
    for spec_path in [
        CONTROL_CREATE_SPEC_PATH,
        RISK_CREATE_SPEC_PATH,
        MONITOR_CREATE_SPEC_PATH,
    ] {
        let skeleton = create_example(&a, spec_path).unwrap().unwrap();
        assert!(
            skeleton.contains("connectionId") && skeleton.contains("fields"),
            "{spec_path}: {skeleton}"
        );
    }
}

#[test]
fn control_target_resolves_create_and_unlink() {
    let action = ControlTicketAction::Unlink {
        workspace_id: "1".into(),
        control_id: "2".into(),
        ticket_id: "3".into(),
    };
    let (path, op) = control_target(&action).unwrap();
    assert_eq!(path, "/workspaces/1/controls/2");
    assert!(matches!(op, TicketOp::Unlink { ticket_id: "3" }));
    let action = ControlTicketAction::Create {
        workspace_id: Some("1".into()),
        control_id: Some("2".into()),
        args: args(),
    };
    assert!(matches!(control_target(&action).unwrap().1, TicketOp::Create(_)));
}

#[test]
fn create_without_ids_is_an_error_for_every_parent() {
    let control = ControlTicketAction::Create {
        workspace_id: None,
        control_id: Some("2".into()),
        args: args(),
    };
    assert!(control_target(&control).is_err());
    let risk = RiskTicketAction::Create {
        register_id: None,
        risk_id: None,
        args: args(),
    };
    assert!(risk_target(&risk).is_err());
}

#[test]
fn monitor_target_resolves_create_and_get() {
    let action = MonitorTicketAction::Create {
        workspace_id: Some("1".into()),
        test_id: Some("2".into()),
        args: args(),
    };
    let (path, op) = monitor_target(&action).unwrap();
    assert_eq!(path, "/workspaces/1/monitoring-tests/2");
    assert!(matches!(op, TicketOp::Create(_)));
    let action = MonitorTicketAction::Get {
        workspace_id: "1".into(),
        test_id: "2".into(),
        ticket_id: "externalTicketId:ENG-1".into(),
    };
    assert!(matches!(
        monitor_target(&action).unwrap().1,
        TicketOp::Get {
            ticket_id: "externalTicketId:ENG-1"
        }
    ));
}

#[test]
fn verb_names_the_op_without_its_body() {
    let mut create = args();
    create.data = Some(r#"{"summary": "private-text"}"#.to_string());
    let op = TicketOp::Create(&create);
    assert_eq!(op.verb(), "create");
    assert!(
        format!("{op:?}").contains("private-text"),
        "the op itself carries the body"
    );
    assert_eq!(TicketOp::List { done: None }.verb(), "list");
    assert_eq!(TicketOp::Get { ticket_id: "1" }.verb(), "get");
    assert_eq!(TicketOp::Link { ticket_url: "u" }.verb(), "link");
    assert_eq!(TicketOp::Unlink { ticket_id: "1" }.verb(), "unlink");
}
