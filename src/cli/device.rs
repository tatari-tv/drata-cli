//! clap types for `drata device ...`: devices, their apps, and their
//! compliance documents.

use super::{DeviceDocumentAction, ListArgs};
use clap::{Args, Subcommand, ValueEnum};

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceDocumentType {
    PasswordManagerEvidence,
    AutoUpdatesEvidence,
    HardDriveEncryptionEvidence,
    AntivirusEvidence,
    LockScreenEvidence,
}

/// Sub-collections a device list can expand (spec `DeviceExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum DeviceExpand {
    Asset,
    ComplianceChecks,
    Documents,
    Identifiers,
}

/// Sub-collections one device can expand: the list's plus `deviceApps`.
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum DeviceGetExpand {
    Asset,
    ComplianceChecks,
    Documents,
    Identifiers,
    DeviceApps,
}

/// The MDM a device came from (spec `MobileDeviceManagementSourceTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceSourceType {
    Agent,
    Jamf,
    Intune,
    Kandji,
    Jumpcloud,
    HexnodeUem,
    Unknown,
    Rippling,
    WorkspaceOne,
    Kolide,
    Custom,
    IntuneGccHigh,
    CustomXfa,
    Ninjaone,
}

/// The filters `device list` and `device for-personnel` share.
#[derive(Args, Clone, Debug, Default)]
pub struct DeviceFilters {
    /// Only the device with this external ID
    #[arg(long)]
    pub external_id: Option<String>,
    /// Only the device with this MAC address
    #[arg(long)]
    pub mac_address: Option<String>,
    /// Only the device with this serial number
    #[arg(long)]
    pub serial_number: Option<String>,
    /// Only devices from this MDM source
    #[arg(long, value_enum, ignore_case = true)]
    pub source_type: Option<DeviceSourceType>,
    /// Sub-collections to expand (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub expand: Vec<DeviceExpand>,
}

#[derive(Subcommand, Debug)]
pub enum DeviceAction {
    /// List all devices
    List {
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Only devices of this personnel ID
        #[arg(long)]
        personnel_id: Option<u64>,
        #[command(flatten)]
        filters: DeviceFilters,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a device by ID
    Get {
        /// Device ID
        device_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<DeviceGetExpand>,
    },
    /// List devices for a personnel member
    ForPersonnel {
        /// Personnel ID
        personnel_id: String,
        #[command(flatten)]
        filters: DeviceFilters,
        #[command(flatten)]
        list: ListArgs,
    },
    /// List apps installed on a device
    Apps {
        /// Device ID
        device_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Upload a document for a device (multipart with --file, JSON with --data)
    Upload {
        /// Device ID
        device_id: String,
        /// Path to the file to upload (sent multipart; required unless --data)
        #[arg(long, required_unless_present = "data", conflicts_with = "data")]
        file: Option<std::path::PathBuf>,
        /// Document type (required by the spec, unless --data carries `type`)
        #[arg(long = "type", value_enum, ignore_case = true, required_unless_present = "data")]
        doc_type: Option<DeviceDocumentType>,
        /// JSON request body (e.g. `base64File` and `type`): inline JSON, @file, or - for stdin;
        /// --type, when given, overwrites its `type`
        #[arg(long)]
        data: Option<String>,
    },
    /// List, get and remove a device's documents
    Document {
        #[command(subcommand)]
        action: DeviceDocumentAction,
    },
}
