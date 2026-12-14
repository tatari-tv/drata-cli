#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{AssetType, Cli, Commands};
use clap::Parser;

fn action(argv: &[&str]) -> AssetAction {
    let cli = Cli::try_parse_from(["drata", "asset"].iter().chain(argv)).unwrap();
    match cli.command {
        Commands::Asset { action } => action,
        other => panic!("not an asset command: {other:?}"),
    }
}

#[test]
fn example_only_for_create_with_flag() {
    assert!(example_if_requested(&action(&["create", "--example"])).is_some());
    assert!(example_if_requested(&action(&["create", "--name", "a"])).is_none());
    assert!(example_if_requested(&action(&["list"])).is_none());
}

#[test]
fn asset_type_str_roundtrips() {
    assert_eq!(asset_type_str(&AssetType::Physical), "PHYSICAL");
    assert_eq!(asset_type_str(&AssetType::Virtual), "VIRTUAL");
}

#[test]
fn class_types_are_set_only_when_given() {
    let mut flags = Flags::new();
    set_class_types(&mut flags, &[]);
    assert!(flags.is_empty());
    set_class_types(&mut flags, &[AssetClassType::Software, AssetClassType::Code]);
    assert_eq!(
        data::merge_value(None, flags).unwrap(),
        serde_json::json!({"assetClassTypes": ["SOFTWARE", "CODE"]})
    );
}
