#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{DeviceExpand, DeviceSourceType};

#[test]
fn filters_are_sent_under_their_spec_names() {
    let filters = DeviceFilters {
        external_id: Some("ext 1".to_string()),
        mac_address: Some("aa:bb".to_string()),
        serial_number: Some("SN1".to_string()),
        source_type: Some(DeviceSourceType::HexnodeUem),
        expand: vec![DeviceExpand::ComplianceChecks],
    };
    assert_eq!(
        filtered("/devices".to_string(), &filters).finish(),
        "/devices?externalId=ext%201&macAddress=aa:bb&serialNumber=SN1&sourceType=HEXNODE_UEM&expand%5B%5D=complianceChecks"
    );
}

#[test]
fn no_filters_leave_the_path_alone() {
    assert_eq!(
        filtered("/devices".to_string(), &DeviceFilters::default()).finish(),
        "/devices"
    );
}
