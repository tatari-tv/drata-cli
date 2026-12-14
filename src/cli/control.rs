//! clap types for `drata control ...`: controls in a workspace, their
//! requirements and tickets.

use super::{ControlTicketAction, FrameworkTag, ListArgs, SortArgs};
use clap::{Args, Subcommand, ValueEnum};

/// Approval-state filter for `control list` (spec `FilterRequiredApprovalsEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RequiredApprovals {
    PrepareForApprovers,
    NeedsApproval,
    Approved,
    ChangesRequested,
    NoReview,
}

/// Ticket-state filter for `control list` (the spec's inline `ticketStatus` enum).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ControlTicketStatus {
    InProgress,
    Archived,
}

/// Sub-collections `control list` and `control get` can expand (spec
/// `ControlsExpandEnum` and `ControlExpandEnum`, the same values).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum ControlExpand {
    CustomFields,
    EvidenceIds,
    Flags,
    FrameworkTags,
    Owners,
    Requirements,
    TestIds,
    Topics,
}

/// The `control list` filters, each sent only when given.
#[derive(Args, Clone, Debug, Default)]
pub struct ControlFilters {
    /// Only controls that have (true) or lack (false) a monitor
    #[arg(long)]
    pub monitored: Option<bool>,
    /// Only controls that are (true) or are not (false) ready
    #[arg(long)]
    pub ready: Option<bool>,
    /// Only controls with (true) or without (false) evidence
    #[arg(long)]
    pub has_evidence: Option<bool>,
    /// Only controls with (true) or without (false) a policy
    #[arg(long)]
    pub has_policy: Option<bool>,
    /// Only controls with (true) at least one passing test
    #[arg(long)]
    pub has_passing_test: Option<bool>,
    /// Only controls with a task-management ticket in this state
    #[arg(long, value_enum, ignore_case = true)]
    pub ticket_status: Option<ControlTicketStatus>,
    /// Only controls associated with this policy ID
    #[arg(long)]
    pub policy_id: Option<u64>,
    /// Only controls that are (true) or are not (false) enabled
    #[arg(long)]
    pub enabled: Option<bool>,
    /// Only controls that are (true) or are not (false) archived
    #[arg(long)]
    pub archived: Option<bool>,
    /// Filter by approval state (spec param `requiredApprovals`)
    #[arg(long, value_enum, ignore_case = true)]
    pub required_approvals: Option<RequiredApprovals>,
}

/// The body fields of a control, shared by create and update. `customFields`
/// (an array of objects) has no flag: send it in `--data`.
#[derive(Args, Clone, Debug, Default)]
pub struct ControlBodyArgs {
    /// Control name (required on create)
    #[arg(long)]
    pub name: Option<String>,
    /// Control description (required on create)
    #[arg(long)]
    pub description: Option<String>,
    /// Control code, e.g. DCF-37 (required on create)
    #[arg(long)]
    pub code: Option<String>,
    /// The control's guiding question
    #[arg(long)]
    pub question: Option<String>,
    /// The control's activity
    #[arg(long)]
    pub activity: Option<String>,
    /// Report IDs, sent as `reportIds` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub report_id: Vec<u64>,
    /// Policy IDs, sent as `policyIds` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub policy_id: Vec<u64>,
    /// Requirement IDs, sent as `requirementIds` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub requirement_id: Vec<u64>,
    /// User IDs to make owners, sent as `ownersIds` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub owner_id: Vec<u64>,
    /// Control test IDs, sent as `testIds` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub test_id: Vec<u64>,
}

/// The help shared by every `<CONTROL_ID>`.
const CONTROL_ID_HELP: &str = "Control ID, or its code as `code:<CODE>` (e.g. code:DCF-37)";

#[derive(Subcommand, Debug)]
pub enum ControlAction {
    /// List controls in a workspace
    List {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<ControlExpand>,
        #[command(flatten)]
        filters: ControlFilters,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a control by ID or code
    Get {
        /// Workspace ID
        workspace_id: String,
        #[arg(help = CONTROL_ID_HELP)]
        control_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<ControlExpand>,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Create a control in a workspace (JSON body; `customFields` rides --data)
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        #[command(flatten)]
        body: ControlBodyArgs,
        /// External evidence metadata: a JSON array, sent as the string field
        /// `externalEvidenceMetadata` (default `[]`: no evidence)
        #[arg(long)]
        external_evidence_metadata: Option<String>,
        /// Base64 evidence files: a JSON array, sent as the string field
        /// `base64Files` (default `[]`: no evidence)
        #[arg(long)]
        base64_files: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a control (`customFields` rides --data)
    Update {
        /// Workspace ID
        workspace_id: String,
        #[arg(help = CONTROL_ID_HELP)]
        control_id: String,
        #[command(flatten)]
        body: ControlBodyArgs,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// List requirements mapped to a control
    Requirements {
        /// Workspace ID
        workspace_id: String,
        #[arg(help = CONTROL_ID_HELP)]
        control_id: String,
        /// Only requirements of controls with these framework tags (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        framework_tag: Vec<FrameworkTag>,
        /// Leave out these requirement IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        exclude_id: Vec<u64>,
        /// Only requirements of controls in this custom framework (by slug)
        #[arg(long)]
        framework_slug: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Compare control-requirement mappings in a workspace
    Compare {
        /// Workspace ID
        workspace_id: String,
        /// Control IDs to compare (space-separated or repeated; at least one
        /// required). Sent as the spec's `controlIds[]` query parameter.
        #[arg(long, num_args = 1..)]
        control_ids: Vec<u64>,
    },
    /// Tickets linked to a control
    Ticket {
        #[command(subcommand)]
        action: ControlTicketAction,
    },
}
