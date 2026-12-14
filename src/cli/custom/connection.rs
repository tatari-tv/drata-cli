//! clap types for `drata custom-connection ...`: the connections, their HRIS
//! user identities and their devices. Records and sessions are in
//! `connection/record.rs`. Zero logic.

use super::super::{DeviceExpand, ListArgs};
use clap::{Args, Subcommand, ValueEnum};

mod record;
pub use record::*;

/// Sub-collections a custom connection read can expand (spec `CustomConnectionExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum CustomConnectionExpand {
    CreatedByUser,
    CustomResources,
    Workspaces,
}

/// The provider type of a custom connection (spec `providerTypes` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CustomConnectionProviderType {
    Custom,
    Mdm,
    Hris,
}

/// The OS platform of a device (spec `AgentPlatformEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentPlatform {
    Macos,
    Windows,
    Linux,
    Unix,
    Android,
}

#[derive(Subcommand, Debug)]
pub enum CustomConnectionAction {
    /// List custom connections
    List {
        /// Only connections with this name
        #[arg(long)]
        name: Option<String>,
        /// Only connections in this workspace
        #[arg(long)]
        workspace_id: Option<u64>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<CustomConnectionExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one custom connection
    Get {
        /// Custom connection ID
        connection_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<CustomConnectionExpand>,
    },
    /// Create a custom connection (CUSTOM needs `schema` or `sampleData` through --data)
    #[command(after_help = CREATE_HELP)]
    Create {
        /// Connection name (required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        name: Option<String>,
        /// Provider types (space-separated; required unless --data or --example)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        provider_type: Vec<CustomConnectionProviderType>,
        /// What the connection is for
        #[arg(long, conflicts_with = "clear_description")]
        description: Option<String>,
        /// Send `description: null` (no description)
        #[arg(long)]
        clear_description: bool,
        /// The schema key that names each record in the Drata UI (CUSTOM only)
        #[arg(long)]
        display_name_key: Option<String>,
        /// Workspaces to associate (space-separated; CUSTOM only)
        #[arg(long, num_args = 1..)]
        workspace_id: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a custom connection's alias or description
    Update {
        /// Custom connection ID (required unless --example)
        #[arg(required_unless_present = "example")]
        connection_id: Option<String>,
        /// New alias
        #[arg(long, conflicts_with = "clear_client_alias")]
        client_alias: Option<String>,
        /// Send `clientAlias: null` (no alias)
        #[arg(long)]
        clear_client_alias: bool,
        /// New description
        #[arg(long)]
        description: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete a custom connection
    Remove {
        /// Custom connection ID
        connection_id: String,
    },
    /// HR user identities of a custom HRIS connection
    HrisIdentity {
        #[command(subcommand)]
        action: HrisIdentityAction,
    },
    /// Devices of a custom connection
    Device {
        #[command(subcommand)]
        action: CustomDeviceAction,
    },
    /// Custom data records of a custom connection's resource
    Record {
        #[command(subcommand)]
        action: CustomRecordAction,
    },
    /// Upload sessions of a custom connection's resource: batch records, then complete or cancel
    Session {
        #[command(subcommand)]
        action: CustomSessionAction,
    },
    /// The fields of a Custom Connection resource that custom monitoring test logic can evaluate
    ResourceAttribute {
        /// Workspace ID
        workspace_id: String,
        /// Custom Connection ID, or `name:<clientAlias>`
        connection_id: String,
        /// Custom Resource ID, or `name:<resource name>`
        resource_id: String,
    },
}

const CREATE_HELP: &str = "\
CUSTOM connections need `schema` or `sampleData` (one, not both) and `displayNameKey`, \
and `workspaceIds`; put `schema` or `sampleData` in --data. MDM and HRIS connections use \
a fixed model and take none of `schema`, `sampleData` or `displayNameKey`. The server \
checks these rules.";

/// The item flags of `hris-identity upsert`: one record. Each conflicts with
/// `--data`, which is the whole array of records.
#[derive(Args, Debug)]
pub struct HrisIdentityItemArgs {
    /// Your stable id for the person (the upsert key; required unless --data or --example)
    #[arg(long, conflicts_with = "data", required_unless_present_any = ["data", "example"])]
    pub identity_id: Option<String>,
    /// Primary email, used to match a Drata user
    #[arg(long, conflicts_with_all = ["data", "clear_email"])]
    pub email: Option<String>,
    /// Send `email: null`
    #[arg(long, conflicts_with = "data")]
    pub clear_email: bool,
    /// First name
    #[arg(long, conflicts_with_all = ["data", "clear_first_name"])]
    pub first_name: Option<String>,
    /// Send `firstName: null`
    #[arg(long, conflicts_with = "data")]
    pub clear_first_name: bool,
    /// Last name
    #[arg(long, conflicts_with_all = ["data", "clear_last_name"])]
    pub last_name: Option<String>,
    /// Send `lastName: null`
    #[arg(long, conflicts_with = "data")]
    pub clear_last_name: bool,
    /// Job title
    #[arg(long, conflicts_with_all = ["data", "clear_job_title"])]
    pub job_title: Option<String>,
    /// Send `jobTitle: null`
    #[arg(long, conflicts_with = "data")]
    pub clear_job_title: bool,
    /// Employment start (RFC 3339)
    #[arg(long, conflicts_with_all = ["data", "clear_started_at"])]
    pub started_at: Option<String>,
    /// Send `startedAt: null`
    #[arg(long, conflicts_with = "data")]
    pub clear_started_at: bool,
    /// Employment end (RFC 3339); write-once, clear it first to change it
    #[arg(long, conflicts_with_all = ["data", "clear_separated_at"])]
    pub separated_at: Option<String>,
    /// Send `separatedAt: null` (clears a stored end date, reactivating the record)
    #[arg(long, conflicts_with = "data")]
    pub clear_separated_at: bool,
}

#[derive(Subcommand, Debug)]
pub enum HrisIdentityAction {
    /// List the active HR user identities of a custom HRIS connection
    List {
        /// Custom connection ID
        connection_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one HR user identity
    Get {
        /// Custom connection ID
        connection_id: String,
        /// Drata's numeric id, or `identity-id:<your identity id>`
        user_identity_id: String,
    },
    /// Create or update HR user identities, keyed by `identityId`
    #[command(after_help = UPSERT_HELP)]
    Upsert {
        /// Custom connection ID (required unless --example)
        #[arg(required_unless_present = "example")]
        connection_id: Option<String>,
        #[command(flatten)]
        item: HrisIdentityItemArgs,
        /// The whole array of records (1 to 1000): inline JSON, @file, or - for stdin; conflicts with the item flags
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete an HR user identity (a soft delete, for records sent in error)
    Remove {
        /// Custom connection ID
        connection_id: String,
        /// Drata's numeric id, or `identity-id:<your identity id>`
        user_identity_id: String,
    },
}

const UPSERT_HELP: &str = "\
The item flags send one record; --data sends the whole array (1 to 1000 records) and \
takes no item flags. Omitted fields keep their value; a --clear-* flag (or null in \
--data) clears one. Other fields (managerId, managerName, secondaryEmail, isContractor) \
go through --data. The server answers one row per record, each with its own statusCode: \
every row prints, and the command exits 1 if any row's statusCode is not 2xx, or if \
the response holds fewer rows than records sent (the missing records have no outcome).";

#[derive(Subcommand, Debug)]
pub enum CustomDeviceAction {
    /// List the devices of a connection (beta)
    List {
        /// Connection ID
        connection_id: String,
        /// Only the device with this external ID
        #[arg(long)]
        external_id: Option<String>,
        /// Only devices with these MAC addresses (comma-separated, as the API takes them)
        #[arg(long)]
        mac_address: Option<String>,
        /// Only the device with this serial number
        #[arg(long)]
        serial_number: Option<String>,
        /// Only devices of this personnel ID
        #[arg(long)]
        personnel_id: Option<u64>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<DeviceExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a device, or update the one matching its serial number, MAC address or external ID (beta)
    Upsert {
        /// Custom connection ID (required unless --example)
        #[arg(required_unless_present = "example")]
        connection_id: Option<String>,
        /// Personnel ID, or `email:<address>` (required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        personnel_id: Option<String>,
        /// OS platform (required unless --data or --example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        platform_name: Option<AgentPlatform>,
        /// OS version (required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        platform_version: Option<String>,
        /// Device name
        #[arg(long)]
        alias: Option<String>,
        /// Hardware serial number
        #[arg(long)]
        serial_number: Option<String>,
        /// MAC address
        #[arg(long, conflicts_with = "clear_mac_address")]
        mac_address: Option<String>,
        /// Send `macAddress: null`
        #[arg(long)]
        clear_mac_address: bool,
        /// Your unique id for the device
        #[arg(long)]
        external_id: Option<String>,
        /// Hardware model
        #[arg(long)]
        model: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete a device from a custom connection
    Remove {
        /// Custom connection ID
        connection_id: String,
        /// Device ID
        device_id: String,
    },
}
