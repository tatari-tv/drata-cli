//! clap types for `drata asset ...`.

use super::{EmploymentStatus, ListArgs};
use clap::{Subcommand, ValueEnum};

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AssetType {
    Physical,
    Virtual,
}

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AssetClassType {
    Hardware,
    Policy,
    Document,
    Personnel,
    Software,
    Code,
    Container,
    Compute,
    Networking,
    Database,
    Storage,
}

/// The system an asset came from (spec `AssetProviderEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AssetProvider {
    DrataDev,
    Agent,
    Drata,
    Google,
    #[value(name = "MICROSOFT_365")]
    Microsoft365,
    Jamf,
    Intune,
    OktaIdentity,
    Kandji,
    Jumpcloud,
    HexnodeUem,
    Rippling,
    Aws,
    MergedevOnelogin,
    MergedevJumpcloud,
    WorkspaceOne,
    CsvIdp,
    AwsGovCloud,
    Azure,
    Gcp,
    #[value(name = "MICROSOFT_365_GCC_HIGH")]
    Microsoft365GccHigh,
    MergedevCyberark,
    Kolide,
    MergedevPingone,
    AwsOrgUnits,
    IntuneGccHigh,
    CustomXfa,
    Ninjaone,
}

/// Sub-collections an asset read can expand (spec `AssetExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AssetExpand {
    Device,
    AssetClassTypes,
    ComplianceChecks,
    CustomFields,
    Identifiers,
    Owner,
}

#[derive(Subcommand, Debug)]
pub enum AssetAction {
    /// List all assets
    List {
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Stop after this many items (pages stop as soon as it is reached)
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..), conflicts_with = "count")]
        limit: Option<u64>,
        /// Only assets of this class type
        #[arg(long, value_enum, ignore_case = true)]
        asset_class_type: Option<AssetClassType>,
        /// Only assets of this type
        #[arg(long, value_enum, ignore_case = true)]
        asset_type: Option<AssetType>,
        /// Only assets from this provider
        #[arg(long, value_enum, ignore_case = true)]
        asset_provider: Option<AssetProvider>,
        /// Only assets owned by this user ID
        #[arg(long)]
        user_id: Option<u64>,
        /// Only assets whose owner has this employment status
        #[arg(long, value_enum, ignore_case = true)]
        employment_status: Option<EmploymentStatus>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AssetExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get an asset by ID
    Get {
        /// Asset ID
        asset_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AssetExpand>,
    },
    /// Create an asset (custom fields go in --data `customFields`)
    Create {
        /// Asset name (required unless --data or --example)
        #[arg(long)]
        name: Option<String>,
        /// Description (required unless --data or --example)
        #[arg(long)]
        description: Option<String>,
        /// Asset type, PHYSICAL or VIRTUAL (required unless --data or --example)
        #[arg(long, value_enum, ignore_case = true)]
        asset_type: Option<AssetType>,
        /// Asset class types (space-separated or repeated; at least one
        /// required unless --data or --example)
        #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
        asset_class_types: Vec<AssetClassType>,
        /// Owner user ID (required unless --data or --example)
        #[arg(long)]
        owner_id: Option<u64>,
        /// Free-form notes
        #[arg(long)]
        notes: Option<String>,
        /// An ID associated with the asset (e.g. a serial number)
        #[arg(long)]
        associated_id: Option<String>,
        /// An externally sourced unique identifier, for a virtual asset
        #[arg(long)]
        external_id: Option<String>,
        /// The source account of a virtual asset (e.g. an account ID)
        #[arg(long)]
        external_owner_id: Option<String>,
        /// When the asset was removed, RFC 3339 date-time
        #[arg(long)]
        removed_at: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update an asset (custom fields go in --data `customFields`)
    Update {
        /// Asset ID
        asset_id: String,
        /// New name
        #[arg(long)]
        name: Option<String>,
        /// New description
        #[arg(long)]
        description: Option<String>,
        /// New asset type
        #[arg(long, value_enum, ignore_case = true)]
        asset_type: Option<AssetType>,
        /// Replace the asset class types (space-separated or repeated)
        #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
        asset_class_types: Vec<AssetClassType>,
        /// New owner user ID
        #[arg(long)]
        owner_id: Option<u64>,
        /// New notes
        #[arg(long)]
        notes: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Delete an asset by ID
    Remove {
        /// Asset ID
        asset_id: String,
    },
}
