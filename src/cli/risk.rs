//! clap types for `drata risk ...`: risks in a register, their search,
//! insights, documents and tickets.

use super::{ListArgs, RiskDocumentAction, RiskSort, RiskTicketAction};
use clap::{Args, Subcommand, ValueEnum};

/// A risk's treatment plan (spec `RiskTreatmentPlanEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskTreatmentPlan {
    Untreated,
    Accept,
    Transfer,
    Avoid,
    Mitigate,
}

/// A risk's status (spec `RiskStatusTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskStatus {
    Active,
    Archived,
    Closed,
}

/// Risk kind filter (spec `RiskVersionTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskKind {
    Internal,
    External,
}

/// Sub-collections a risk list, get or search can expand (spec
/// `RiskExpandV2Enum`, `RiskExpandEnum` and `RiskSearchExpandEnum`, the same
/// values).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum RiskExpand {
    Owners,
    Reviewers,
    Controls,
    Categories,
    Documents,
    Notes,
    Tickets,
    Tasks,
    CustomFields,
}

/// Facets `risk search` can count (spec `RiskSearchFacetEnum`). `RiskRegisterId`
/// is valid only across all registers (`RiskSearchInRegisterFacetEnum` omits it).
#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
#[clap(rename_all = "camelCase")]
pub enum RiskSearchFacet {
    Status,
    TreatmentPlan,
    Type,
    Categories,
    Controls,
    OwnerEmails,
    ReviewerEmails,
    VendorNames,
    RiskRegisterId,
}

#[derive(Args, Debug)]
pub struct RiskSearchArgs {
    /// Search one risk register; omit to search every register
    #[arg(long)]
    pub register_id: Option<String>,
    /// Search only these risk registers (space-separated IDs); the one-register search takes --register-id instead
    #[arg(long = "risk-register-id", num_args = 1.., conflicts_with = "register_id")]
    pub risk_register_ids: Vec<u64>,
    /// Free-text query (max 191 chars)
    #[arg(long)]
    pub q: Option<String>,
    /// Statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub status: Vec<RiskStatus>,
    /// Treatment plans to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub treatment_plan: Vec<RiskTreatmentPlan>,
    /// Risk kinds to match (space-separated)
    #[arg(long = "type", num_args = 1.., value_enum, ignore_case = true)]
    pub kinds: Vec<RiskKind>,
    /// Minimum inherent score
    #[arg(long)]
    pub inherent_score_gte: Option<f64>,
    /// Maximum inherent score
    #[arg(long)]
    pub inherent_score_lte: Option<f64>,
    /// Minimum residual score
    #[arg(long)]
    pub residual_score_gte: Option<f64>,
    /// Maximum residual score
    #[arg(long)]
    pub residual_score_lte: Option<f64>,
    /// Category names to match (space-separated)
    #[arg(long = "category", num_args = 1..)]
    pub categories: Vec<String>,
    /// Control codes to match (space-separated)
    #[arg(long = "control", num_args = 1..)]
    pub controls: Vec<String>,
    /// Owner emails to match (space-separated)
    #[arg(long = "owner-email", num_args = 1..)]
    pub owner_emails: Vec<String>,
    /// Reviewer emails to match (space-separated)
    #[arg(long = "reviewer-email", num_args = 1..)]
    pub reviewer_emails: Vec<String>,
    /// Vendor names to match (space-separated)
    #[arg(long = "vendor-name", num_args = 1..)]
    pub vendor_names: Vec<String>,
    /// Only risks linked to a vendor
    #[arg(long)]
    pub vendor_linked: bool,
    /// Only risks whose anticipated completion date is on or after this ISO 8601 date-time
    #[arg(long)]
    pub anticipated_completion_date_gte: Option<String>,
    /// Only risks whose anticipated completion date is on or before this ISO 8601 date-time
    #[arg(long)]
    pub anticipated_completion_date_lte: Option<String>,
    /// Only risks completed on or after this ISO 8601 date-time
    #[arg(long)]
    pub completed_date_gte: Option<String>,
    /// Only risks completed on or before this ISO 8601 date-time
    #[arg(long)]
    pub completed_date_lte: Option<String>,
    /// Custom field equality filters as `<id|name>=<value>` (space-separated; a numeric
    /// left side is a customFieldId, anything else a field name; AND-ed)
    #[arg(long, num_args = 1..)]
    pub custom_field: Vec<String>,
    /// Custom field range filters as `<id|name>=<gte>..<lte>` (space-separated; either bound
    /// may be empty, one is required; AND-ed)
    #[arg(long, num_args = 1..)]
    pub custom_range_field: Vec<String>,
    /// Sub-collections to expand (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub expand: Vec<RiskExpand>,
    /// Count these facets: fetches one page and prints the whole
    /// {data, pagination, facets} envelope as JSON (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true, conflicts_with = "count")]
    pub facet: Vec<RiskSearchFacet>,
    #[command(flatten)]
    pub list: ListArgs<RiskSort>,
}

/// The body fields of a risk, shared by create and update. `customFields` (an
/// array of objects) has no flag: send it in `--data`.
#[derive(Args, Clone, Debug, Default)]
pub struct RiskBodyArgs {
    /// Risk title (required on create)
    #[arg(long)]
    pub title: Option<String>,
    /// Risk description (required on create)
    #[arg(long)]
    pub description: Option<String>,
    /// Treatment plan
    #[arg(long, value_enum, ignore_case = true)]
    pub treatment_plan: Option<RiskTreatmentPlan>,
    /// What is being done to treat the risk (not with treatment plan UNTREATED)
    #[arg(long)]
    pub treatment_details: Option<String>,
    /// Impact score (1-5 by default; the register's scale sets the maximum)
    #[arg(long)]
    pub impact: Option<f64>,
    /// Likelihood score (1-5 by default; the register's scale sets the maximum)
    #[arg(long)]
    pub likelihood: Option<f64>,
    /// Residual impact score after treatment
    #[arg(long)]
    pub residual_impact: Option<f64>,
    /// Residual likelihood score after treatment
    #[arg(long)]
    pub residual_likelihood: Option<f64>,
    /// Status
    #[arg(long, value_enum, ignore_case = true)]
    pub status: Option<RiskStatus>,
    /// Date the risk was identified (YYYY-MM-DD)
    #[arg(long, conflicts_with = "clear_identified_at")]
    pub identified_at: Option<String>,
    /// Clear the identified date (sends `identifiedAt: null`)
    #[arg(long)]
    pub clear_identified_at: bool,
    /// Target date to complete treatment (not with treatment plan UNTREATED)
    #[arg(long)]
    pub anticipated_completion_date: Option<String>,
    /// Date treatment was completed (not with treatment plan UNTREATED)
    #[arg(long)]
    pub completion_date: Option<String>,
    /// Category IDs, sent as `categories: [{"id": N}]` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub category_id: Vec<u64>,
    /// Owner user IDs, sent as `owners: [{"id": N}]` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub owner_id: Vec<u64>,
    /// Reviewer user IDs, sent as `reviewers: [{"id": N}]` (not with treatment plan UNTREATED)
    #[arg(long, num_args = 1..)]
    pub reviewer_id: Vec<u64>,
    /// Control IDs, sent as `controls: [{"id": N}]` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub control_id: Vec<u64>,
}

#[derive(Subcommand, Debug)]
pub enum RiskAction {
    /// List risks in a risk register
    List {
        /// Risk register ID
        register_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskExpand>,
        /// Only risks whose title contains this text (case-insensitive)
        #[arg(long)]
        title: Option<String>,
        /// Only risks with this status
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<RiskStatus>,
        /// Only risks with this treatment plan
        #[arg(long, value_enum, ignore_case = true)]
        treatment_plan: Option<RiskTreatmentPlan>,
        /// Only risks scoring at least this (impact x likelihood, 1-25)
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=25))]
        min_score: Option<u8>,
        /// Only risks scoring at most this (impact x likelihood, 1-25)
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=25))]
        max_score: Option<u8>,
        /// Only risks linked to this vendor ID
        #[arg(long)]
        vendor_id: Option<u64>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a single risk by ID
    Get {
        /// Risk register ID
        register_id: String,
        /// Risk ID (a number or a risk code such as RISK-001)
        risk_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskExpand>,
    },
    /// Create a risk in a register (`customFields` rides --data)
    Create {
        /// Risk register ID (required unless --example)
        #[arg(required_unless_present = "example")]
        register_id: Option<String>,
        #[command(flatten)]
        body: RiskBodyArgs,
        /// Vendor this risk relates to (makes it an external risk)
        #[arg(long)]
        vendor_id: Option<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a risk (`customFields` rides --data)
    Update {
        /// Risk register ID
        register_id: String,
        /// Risk ID (a number or a risk code such as RISK-001)
        risk_id: String,
        #[command(flatten)]
        body: RiskBodyArgs,
        /// Vendor this risk relates to (makes it an external risk)
        #[arg(long, conflicts_with = "clear_vendor")]
        vendor_id: Option<u64>,
        /// Detach the vendor, making the risk internal again (sends `vendorId: null`)
        #[arg(long)]
        clear_vendor: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Get a register's risk analytics: posture distribution, treatment overview, heatmap, category breakdown,
    /// scoring progress and historical trends
    Insights {
        /// Risk register ID
        register_id: String,
        /// Only risks owned by these user IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        owner_id: Vec<u64>,
        /// Only risks with these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<RiskStatus>,
    },
    /// Upload one or more documents to a risk (multipart)
    Upload {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Path(s) to the file(s) to upload (space-separated or repeated; at
        /// least one required). Sent as the spec's `files` multipart parts.
        #[arg(long = "file", num_args = 1..)]
        files: Vec<std::path::PathBuf>,
    },
    /// Delete a risk
    Remove {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
    },
    /// Search risks across all registers, or within one with --register-id
    Search(RiskSearchArgs),
    /// Tickets linked to a risk
    Ticket {
        #[command(subcommand)]
        action: RiskTicketAction,
    },
    /// List, get and remove a risk's documents
    Document {
        #[command(subcommand)]
        action: RiskDocumentAction,
    },
}
