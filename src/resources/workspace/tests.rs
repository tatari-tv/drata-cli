#![allow(clippy::unwrap_used)]
use super::*;

#[test]
fn list_path_is_bare_without_expand() {
    assert_eq!(list_path(&[]), "/workspaces");
}

#[test]
fn list_path_sends_each_expand_under_its_spec_name() {
    assert_eq!(
        list_path(&[WorkspaceExpand::Frameworks, WorkspaceExpand::PersonnelScope]),
        "/workspaces?expand%5B%5D=frameworks&expand%5B%5D=personnelScope"
    );
}
