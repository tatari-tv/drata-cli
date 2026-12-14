#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{PolicyAction, PolicySourceType};

#[test]
fn example_only_for_create_with_flag() {
    let create_example = PolicyAction::Create {
        data: None,
        name: None,
        owner_id: None,
        source_type: None,
        description: None,
        renewal_date: None,
        file: None,
        example: true,
    };
    assert!(example_if_requested(&create_example).is_some());

    let create_no_example = PolicyAction::Create {
        data: None,
        name: Some("p".to_string()),
        owner_id: None,
        source_type: None,
        description: None,
        renewal_date: None,
        file: None,
        example: false,
    };
    assert!(example_if_requested(&create_no_example).is_none());

    let list = PolicyAction::List {
        list: Default::default(),
        all: false,
        expand: vec![],
    };
    assert!(example_if_requested(&list).is_none());
}

#[test]
fn source_type_str_roundtrips() {
    assert_eq!(source_type_str(&PolicySourceType::Uploaded), "UPLOADED");
    assert_eq!(source_type_str(&PolicySourceType::External), "EXTERNAL");
}
