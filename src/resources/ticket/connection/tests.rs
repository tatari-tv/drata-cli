#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::TicketingListDirectoryType;

#[test]
fn list_and_issue_types_are_unpaged_gets() {
    assert_eq!(
        request(&TicketingConnectionAction::List).unwrap(),
        Request::Get("/ticketing-connections".into())
    );
    let action = TicketingConnectionAction::IssueTypes {
        connection_id: 4,
        project_id: Some("10000".into()),
        project_name: None,
        external_workspace_id: Some("acme co".into()),
    };
    assert_eq!(
        request(&action).unwrap(),
        Request::Get("/ticketing-connections/4/issue-types?projectId=10000&externalWorkspaceId=acme%20co".into())
    );
}

#[test]
fn issue_type_fields_encodes_the_issue_type_and_sends_every_filter() {
    let action = TicketingConnectionAction::IssueTypeFields {
        connection_id: 4,
        issue_type_id: "a/b".into(),
        project_id: Some("P".into()),
        project_name: Some("N".into()),
        list_id: Some("L".into()),
        team_id: Some("T".into()),
        external_workspace_id: Some("W".into()),
        organization: Some("O".into()),
    };
    assert_eq!(
        request(&action).unwrap(),
        Request::Get(
            "/ticketing-connections/4/issue-types/a%2Fb/fields?projectId=P&projectName=N&listId=L&teamId=T\
             &externalWorkspaceId=W&organization=O"
                .into()
        )
    );
}

#[test]
fn option_lists_drain_with_only_the_filters_given() {
    let lists = TicketingConnectionAction::Lists {
        connection_id: 4,
        search: None,
        directory_id: Some("26".into()),
        directory_type: Some(TicketingListDirectoryType::FolderlessList),
    };
    assert_eq!(
        request(&lists).unwrap(),
        Request::Drain("/ticketing-connections/4/lists?directoryId=26&directoryType=folderlessList".into())
    );
    let projects = TicketingConnectionAction::Projects {
        connection_id: 4,
        search: None,
        external_workspace_id: None,
    };
    assert_eq!(
        request(&projects).unwrap(),
        Request::Drain("/ticketing-connections/4/projects".into())
    );
    let teams = TicketingConnectionAction::Teams {
        connection_id: 4,
        search: Some("plat".into()),
    };
    assert_eq!(
        request(&teams).unwrap(),
        Request::Drain("/ticketing-connections/4/teams?search=plat".into())
    );
}
