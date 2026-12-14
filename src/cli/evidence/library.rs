//! clap types for `drata evidence ...`: the Evidence Library
//! (`/workspaces/{w}/evidence-library`). The spec marks its reads, create and
//! update "Superseded by" the evidence item ops (`drata evidence-item`), and
//! each verb's help says which.

use super::super::ListArgs;
use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RenewalScheduleType {
    OneMonth,
    TwoMonths,
    ThreeMonths,
    SixMonths,
    OneYear,
    Custom,
    None,
}

/// Sub-collections an evidence library read can expand (spec `EvidenceLibraryExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum EvidenceLibraryExpand {
    User,
    Controls,
    RenewalSchemaAndVersions,
}

/// Sub-collections an evidence library version can expand (spec `EvidenceLibraryVersionExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum EvidenceLibraryVersionExpand {
    DownloadUrl,
}

/// Evidence library statuses a list filters on (spec `EvidenceStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceLibraryStatus {
    NeedsArtifact,
    Error,
    Ready,
    ExpiringSoon,
    Expired,
    NeedsSource,
    NeedsAttention,
}

/// The body fields `evidence create` and `evidence update` share. Every
/// nullable one has a `--clear-*` that sends `null`.
#[derive(Args, Clone, Debug, Default)]
pub struct EvidenceLibraryFields {
    /// Description
    #[arg(long, conflicts_with = "clear_description")]
    pub description: Option<String>,
    /// Send `description: null`
    #[arg(long)]
    pub clear_description: bool,
    /// Implementation guidance
    #[arg(long, conflicts_with = "clear_implementation_guidance")]
    pub implementation_guidance: Option<String>,
    /// Send `implementationGuidance: null`
    #[arg(long)]
    pub clear_implementation_guidance: bool,
    /// Artifact renewal date, YYYY-MM-DD (required with --renewal-schedule-type CUSTOM)
    #[arg(long, conflicts_with = "clear_renewal_date")]
    pub renewal_date: Option<String>,
    /// Send `renewalDate: null`
    #[arg(long)]
    pub clear_renewal_date: bool,
    /// Control IDs to link (space-separated; on update, replaces the links)
    #[arg(long = "control-id", num_args = 1.., conflicts_with = "clear_control_ids")]
    pub control_ids: Vec<u64>,
    /// Send `controlIds: null`
    #[arg(long)]
    pub clear_control_ids: bool,
    /// Ticket URL artifact source
    #[arg(long, conflicts_with = "clear_ticket_url")]
    pub ticket_url: Option<String>,
    /// Send `ticketUrl: null`
    #[arg(long)]
    pub clear_ticket_url: bool,
    /// Date the artifact was filed, YYYY-MM-DD (required with an artifact source)
    #[arg(long)]
    pub filed_at: Option<String>,
    /// Owner user ID (required with an artifact source on create)
    #[arg(long)]
    pub owner_id: Option<u64>,
}

#[derive(Subcommand, Debug)]
pub enum EvidenceAction {
    /// List evidence library items in a workspace (superseded by `evidence-item list`)
    List {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Only items with this name
        #[arg(long)]
        name: Option<String>,
        /// Only items with these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<EvidenceLibraryStatus>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<EvidenceLibraryExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get an evidence library item by ID (superseded by `evidence-item get`)
    Get {
        /// Workspace ID
        workspace_id: String,
        /// Evidence library item ID
        evidence_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<EvidenceLibraryExpand>,
    },
    /// Create an evidence library item; one artifact source at most: --file (multipart),
    /// --file-key, --url, --ticket-url, or `base64File` in --data (superseded by `evidence-item create`)
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Item name (required unless --data or --example)
        #[arg(long)]
        name: Option<String>,
        /// Renewal schedule type (required with an artifact source)
        #[arg(long, value_enum, ignore_case = true)]
        renewal_schedule_type: Option<RenewalScheduleType>,
        /// URL artifact source
        #[arg(long)]
        url: Option<String>,
        #[command(flatten)]
        fields: EvidenceLibraryFields,
        /// File to upload as the artifact (multipart)
        #[arg(
            long,
            conflicts_with = "file_key",
            requires = "filed_at",
            requires = "owner_id",
            requires = "renewal_schedule_type"
        )]
        file: Option<PathBuf>,
        /// Pre-uploaded S3 object key to use as the artifact (from `POST /upload-urls`)
        #[arg(
            long,
            requires = "filed_at",
            requires = "owner_id",
            requires = "renewal_schedule_type"
        )]
        file_key: Option<String>,
        /// JSON request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long, conflicts_with = "file")]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update an evidence library item; a new artifact (--file multipart, --url,
    /// --ticket-url, or `base64File` in --data) needs --filed-at and --renewal-schedule-type
    /// (superseded by `evidence-item update`)
    Update {
        /// Workspace ID
        workspace_id: String,
        /// Evidence library item ID
        evidence_id: String,
        /// New name
        #[arg(long)]
        name: Option<String>,
        /// Renewal schedule type (required with a new artifact)
        #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_renewal_schedule_type")]
        renewal_schedule_type: Option<RenewalScheduleType>,
        /// Send `renewalScheduleType: null`
        #[arg(long)]
        clear_renewal_schedule_type: bool,
        /// URL artifact source
        #[arg(long, conflicts_with = "clear_url")]
        url: Option<String>,
        /// Send `url: null`
        #[arg(long)]
        clear_url: bool,
        #[command(flatten)]
        fields: EvidenceLibraryFields,
        /// File to upload as a new artifact (multipart)
        #[arg(long)]
        file: Option<PathBuf>,
        /// JSON request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long, conflicts_with = "file")]
        data: Option<String>,
    },
    /// Remove an evidence library item
    Remove {
        /// Workspace ID
        workspace_id: String,
        /// Evidence library item ID
        evidence_id: String,
    },
    /// Get a specific version of an evidence library item
    /// (superseded by `evidence-item get --expand artifacts`)
    GetVersion {
        /// Workspace ID
        workspace_id: String,
        /// Evidence library item ID
        evidence_id: String,
        /// Version ID
        version_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<EvidenceLibraryVersionExpand>,
    },
}
