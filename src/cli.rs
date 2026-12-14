//! All clap derive types. Zero logic lives here.
//!
//! Two-level command tree: `Commands` (one variant per tag/area) -> per-tag
//! `*Action` subcommand enum -> verbs. Auth onboarding (`login`/`logout`/
//! `whoami`/`auth`) sits at the top level since it gates everything else.
//! SafeBase commands nest under `safebase`.

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

mod access;
mod asset;
mod audit;
mod connection;
mod custom;
mod device;
mod event;
mod evidence;
mod exclusion;
mod identity;
mod list;
mod monitor;
mod personnel;
mod policy;
mod risk;
mod safebase;
mod ticket;
mod upload;
mod user;
mod vendor;
pub use access::*;
pub use asset::*;
pub use audit::*;
pub use connection::*;
pub use custom::*;
pub use device::*;
pub use event::*;
pub use evidence::*;
pub use exclusion::*;
pub use identity::*;
pub use list::*;
pub use monitor::*;
pub use personnel::*;
pub use policy::*;
pub use risk::*;
pub use safebase::*;
pub use ticket::*;
pub use upload::*;
pub use user::*;
pub use vendor::*;

#[derive(Parser, Debug)]
#[command(
    name = "drata",
    about = "Drata and SafeBase CLI: the Drata GRC API and the SafeBase Trust Center API",
    version = env!("BUILD_VERSION"),
    after_help = "Credentials: ~/.config/drata/credentials.json (profiles), \
                  or DRATA_API_KEY / DRATA_REGION / DRATA_PROFILE env vars, or --api-key.\n\
                  SafeBase has its own credential: `drata safebase login`, or SAFEBASE_API_KEY.\n\
                  Logs: ~/.local/share/drata/logs/drata.log"
)]
pub struct Cli {
    /// Path to config file (reserved; credentials live in credentials.json)
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,

    /// API key for the backend the command calls (overrides env and
    /// credentials file). On auth/whoami, the Drata key
    #[arg(long, global = true)]
    pub api_key: Option<String>,

    /// Drata region (us, eu, apac). Drata commands only
    #[arg(long, global = true)]
    pub region: Option<String>,

    /// Credentials profile to use
    #[arg(long, global = true)]
    pub profile: Option<String>,

    /// Allow mutating (non-GET) requests for this invocation, on the
    /// backend the command calls. On auth/whoami, the Drata credential
    #[arg(long = "allow-writes", global = true)]
    pub allow_writes: bool,

    /// Bypass confirmation prompts for mutating operations (POST/PUT/PATCH/DELETE)
    #[arg(long, global = true)]
    pub yes: bool,

    /// Output format
    #[arg(long, value_enum, global = true)]
    pub output: Option<OutputFormat>,

    /// Log level
    #[arg(short, long, global = true, value_enum, ignore_case = true)]
    pub log_level: Option<LogLevel>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "kebab-case")]
pub enum OutputFormat {
    Json,
    Table,
    Auto,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
#[clap(rename_all = "kebab-case")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Off,
}

impl LogLevel {
    /// The lowercase string `EnvFilter` expects.
    pub fn as_str(self) -> &'static str {
        match self {
            LogLevel::Trace => "trace",
            LogLevel::Debug => "debug",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
            LogLevel::Off => "off",
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Save a credential profile (api key + region + write flag)
    Login {
        /// API key to store
        #[arg(long)]
        api_key: String,
        /// Region for this profile (us, eu, apac)
        #[arg(long, default_value = "us")]
        region: String,
        /// Mark this credential write-enabled (allows non-GET requests)
        #[arg(long = "allow-writes")]
        allow_writes: bool,
    },
    /// Remove only the Drata credential from the profile (a SafeBase credential stays)
    Logout,
    /// Show the active credential, region, and where the key resolved from
    Whoami,
    /// Show auth diagnostics (works without a configured key)
    Auth,
    /// Manage vendors and their questionnaires
    Vendor {
        #[command(subcommand)]
        action: VendorAction,
    },
    /// List vendor assessment criteria
    VendorCriteria {
        #[command(subcommand)]
        action: VendorCriteriaAction,
    },
    /// List vendor criteria creation jobs
    VendorCriteriaCreation {
        #[command(subcommand)]
        action: VendorCriteriaCreationAction,
    },
    /// List vendor questionnaire templates and their questions
    VendorQuestionnaireTemplate {
        #[command(subcommand)]
        action: VendorQuestionnaireTemplateAction,
    },
    /// List vendor risk levels
    VendorRiskLevel {
        #[command(subcommand)]
        action: VendorRiskLevelAction,
    },
    /// List security reviews across every vendor
    VendorSecurityReview {
        #[command(subcommand)]
        action: VendorSecurityReviewsAction,
    },
    /// Manage risks in a risk register
    Risk {
        #[command(subcommand)]
        action: RiskAction,
    },
    /// Manage controls in a workspace
    Control {
        #[command(subcommand)]
        action: ControlAction,
    },
    /// List and get devices, and upload a device's compliance documents
    Device {
        #[command(subcommand)]
        action: DeviceAction,
    },
    /// Manage personnel records, search them, and scope workspaces by personnel group
    Personnel {
        #[command(subcommand)]
        action: PersonnelAction,
    },
    /// List personnel groups (teams and departments)
    Group {
        #[command(subcommand)]
        action: GroupAction,
    },
    /// List, create and remove personnel compliance-check exclusions
    ComplianceCheckExclusion {
        #[command(subcommand)]
        action: ComplianceCheckExclusionAction,
    },
    /// List, get and create custom field definitions
    CustomField {
        #[command(subcommand)]
        action: CustomFieldAction,
    },
    /// List, inspect and act on Infrastructure User Identities
    InfrastructureIdentity {
        #[command(subcommand)]
        action: InfrastructureIdentityAction,
    },
    /// List, inspect and act on Version Control User Identities
    VersionControlIdentity {
        #[command(subcommand)]
        action: VersionControlIdentityAction,
    },
    /// Manage Standard Connections: AWS, Azure, GCP and GitLab
    Connection {
        #[command(subcommand)]
        action: ConnectionAction,
    },
    /// Inspect Custom Connections
    CustomConnection {
        #[command(subcommand)]
        action: CustomConnectionAction,
    },
    /// List policy languages and language versions
    PolicyLanguage {
        #[command(subcommand)]
        action: PolicyLanguageAction,
    },
    /// Manage policies
    Policy {
        #[command(subcommand)]
        action: PolicyAction,
    },
    /// Manage evidence library items in a workspace (superseded by `evidence-item`)
    Evidence {
        #[command(subcommand)]
        action: EvidenceAction,
    },
    /// Manage evidence items and their artifacts in a workspace (the spec's Evidence tag)
    EvidenceItem {
        #[command(subcommand)]
        action: EvidenceItemAction,
    },
    /// Manage access review applications, their users, and review periods
    AccessReview {
        #[command(subcommand)]
        action: AccessReviewAction,
    },
    /// Manage frameworks and requirements in a workspace
    Framework {
        #[command(subcommand)]
        action: FrameworkAction,
    },
    /// Manage assets
    Asset {
        #[command(subcommand)]
        action: AssetAction,
    },
    /// Get company information
    Company {
        #[command(subcommand)]
        action: CompanyAction,
    },
    /// List workspaces
    Workspace {
        #[command(subcommand)]
        action: WorkspaceAction,
    },
    /// Manage risk registers (list/get/create/update/delete)
    Register {
        #[command(subcommand)]
        action: RegisterAction,
    },
    /// List and inspect users and roles (read-only)
    User {
        #[command(subcommand)]
        action: UserAction,
    },
    /// Inspect monitoring tests in a workspace
    Monitor {
        #[command(subcommand)]
        action: MonitorAction,
    },
    /// List and inspect audits in a workspace, and decide an audit's DCF suggestions
    Audit {
        #[command(subcommand)]
        action: AuditAction,
    },
    /// List ticketing connections and the projects, issue types, fields, lists
    /// and teams `ticket create` names (read-only)
    TicketingConnection {
        #[command(subcommand)]
        action: TicketingConnectionAction,
    },
    /// List and inspect events (read-only)
    Event {
        #[command(subcommand)]
        action: EventAction,
    },
    /// Request presigned upload URLs and upload files through them
    UploadUrl {
        #[command(subcommand)]
        action: UploadUrlAction,
    },
    /// Generic passthrough to any operation: `raw <METHOD> <path> ...`
    Raw(RawArgs),
    /// SafeBase Trust Center API (its own credential: `drata safebase login`)
    #[command(
        after_help = "Credential: `drata safebase login --api-key <key>`, or SAFEBASE_API_KEY, or --api-key.\n\
                  Writes: a SafeBase credential is read-only unless it was saved with --allow-writes\n\
                  (or --allow-writes is passed). --region applies to Drata only.\n\
                  Any operation without a curated verb: `drata safebase raw --example <METHOD> <path>`."
    )]
    Safebase {
        #[command(subcommand)]
        action: SafebaseAction,
    },
    /// Live write-path check: create, verify, then delete a throwaway
    /// `zzz-clitest-` vendor against the real tenant. Requires a write-enabled
    /// credential and confirms before mutating (bypass with --yes).
    Verify,
}

/// Arguments for the generic `raw` passthrough namespace. Hits the active base
/// URL for any of the spec's operations. Non-GET is subject to the write
/// guardrail enforced in the client.
#[derive(clap::Args, Debug)]
pub struct RawArgs {
    /// HTTP method (GET, POST, PUT, PATCH, DELETE; case-insensitive)
    pub method: String,
    /// Path template under the API base, e.g. /vendors or /vendors/123
    pub path: String,
    /// Query parameters as key=value (repeated or space-separated)
    #[arg(long, num_args = 1..)]
    pub query: Vec<String>,
    /// Request body: inline JSON, @file to read a file, or - for stdin
    #[arg(long)]
    pub data: Option<String>,
    /// Path(s) to file(s) to upload (multipart; space-separated or repeated).
    /// Valid for POST and PUT multipart operations.
    #[arg(long, num_args = 1..)]
    pub file: Vec<std::path::PathBuf>,
    /// Multipart form field name for the uploaded file(s) (default: `file`;
    /// some endpoints expect `files` or `externalEvidence`)
    #[arg(long)]
    pub file_field: Option<String>,
    /// Extra multipart scalar fields as key=value (repeated or space-separated)
    #[arg(long, num_args = 1..)]
    pub field: Vec<String>,
    /// Print the operation's request-body skeleton from the spec and exit
    #[arg(long)]
    pub example: bool,
}

// ---------------------------------------------------------------------------
// Risks
// ---------------------------------------------------------------------------

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskTreatmentPlan {
    Untreated,
    Accept,
    Transfer,
    Avoid,
    Mitigate,
}

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskStatus {
    Active,
    Archived,
    Closed,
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
        /// Sub-collections to expand (space-separated, repeatable)
        #[arg(long, num_args = 1..)]
        expand: Vec<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a single risk by ID
    Get {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Sub-collections to expand (space-separated, repeatable)
        #[arg(long, num_args = 1..)]
        expand: Vec<String>,
    },
    /// Create a risk in a register
    Create {
        /// Risk register ID (required unless --example)
        #[arg(required_unless_present = "example")]
        register_id: Option<String>,
        /// Risk title
        #[arg(long)]
        title: Option<String>,
        /// Description
        #[arg(long)]
        description: Option<String>,
        /// Treatment plan
        #[arg(long, value_enum, ignore_case = true)]
        treatment_plan: Option<RiskTreatmentPlan>,
        /// Impact score (numeric)
        #[arg(long)]
        impact: Option<f64>,
        /// Likelihood score (numeric)
        #[arg(long)]
        likelihood: Option<f64>,
        /// Status
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<RiskStatus>,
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
    /// Update a risk
    Update {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, value_enum, ignore_case = true)]
        treatment_plan: Option<RiskTreatmentPlan>,
        #[arg(long)]
        impact: Option<f64>,
        #[arg(long)]
        likelihood: Option<f64>,
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<RiskStatus>,
        /// Vendor this risk relates to (makes it an external risk)
        #[arg(long)]
        vendor_id: Option<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Get risk insights for a register
    Insights {
        /// Risk register ID
        register_id: String,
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
}

// ---------------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------------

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

#[derive(Subcommand, Debug)]
pub enum ControlAction {
    /// List controls in a workspace
    List {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Sub-collections to expand (space-separated, repeatable)
        #[arg(long, num_args = 1..)]
        expand: Vec<String>,
        /// Filter by approval state (spec param `requiredApprovals`)
        #[arg(long, value_enum, ignore_case = true)]
        required_approvals: Option<RequiredApprovals>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a control by ID
    Get {
        /// Workspace ID
        workspace_id: String,
        /// Control ID
        control_id: String,
        /// Sub-collections to expand (space-separated, repeatable)
        #[arg(long, num_args = 1..)]
        expand: Vec<String>,
    },
    /// Create a control in a workspace (supports multipart --file)
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Control name (required unless --example)
        #[arg(long)]
        name: Option<String>,
        /// Description (required unless --example)
        #[arg(long)]
        description: Option<String>,
        /// Control code (required unless --example)
        #[arg(long)]
        code: Option<String>,
        /// Guiding question
        #[arg(long)]
        question: Option<String>,
        /// Activity description
        #[arg(long)]
        activity: Option<String>,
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
    /// Update a control
    Update {
        /// Workspace ID
        workspace_id: String,
        /// Control ID
        control_id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        question: Option<String>,
        #[arg(long)]
        activity: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// List requirements mapped to a control
    Requirements {
        /// Workspace ID
        workspace_id: String,
        /// Control ID
        control_id: String,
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

// ---------------------------------------------------------------------------
// Frameworks
// ---------------------------------------------------------------------------

#[derive(Subcommand, Debug)]
pub enum FrameworkAction {
    /// List frameworks in a workspace
    List {
        /// Workspace ID
        workspace_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a framework
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Framework name
        #[arg(long)]
        name: Option<String>,
        /// Short name / acronym
        #[arg(long)]
        short_name: Option<String>,
        /// Description
        #[arg(long)]
        description: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a framework
    Update {
        /// Workspace ID
        workspace_id: String,
        /// Framework ID
        framework_id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        description: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// List requirements for a framework
    Requirements {
        /// Workspace ID
        workspace_id: String,
        /// Framework ID
        framework_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    /// A single framework requirement
    Requirement {
        #[command(subcommand)]
        action: FrameworkRequirementAction,
    },
}

// Company
// ---------------------------------------------------------------------------

#[derive(Subcommand, Debug)]
pub enum CompanyAction {
    /// Get company information
    Get,
}

// ---------------------------------------------------------------------------
// Workspaces
// ---------------------------------------------------------------------------

#[derive(Subcommand, Debug)]
pub enum WorkspaceAction {
    /// List all workspaces
    List {
        #[command(flatten)]
        list: ListArgs,
    },
}

// ---------------------------------------------------------------------------
// Risk Registers
// ---------------------------------------------------------------------------

#[derive(Subcommand, Debug)]
pub enum RegisterAction {
    /// List all risk registers
    List {
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a risk register by ID
    Get {
        /// Risk register ID
        register_id: String,
    },
    /// Create a risk register
    Create {
        /// Register name
        #[arg(long)]
        name: Option<String>,
        /// Description
        #[arg(long)]
        description: Option<String>,
        /// Owner personnel IDs (space-separated or repeated).
        /// Omit to leave unset; pass with no values (`--owner-ids`) to clear.
        #[arg(long, num_args = 0..)]
        owner_ids: Option<Vec<u64>>,
        /// Workspace IDs to associate (space-separated or repeated).
        /// Omit to leave unset; pass with no values (`--workspace-ids`) to clear.
        #[arg(long, num_args = 0..)]
        workspace_ids: Option<Vec<u64>>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a risk register
    Update {
        /// Risk register ID
        register_id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        description: Option<String>,
        /// Owner personnel IDs (space-separated or repeated).
        /// Omit to leave unset; pass with no values (`--owner-ids`) to clear all.
        #[arg(long, num_args = 0..)]
        owner_ids: Option<Vec<u64>>,
        /// Workspace IDs to associate (space-separated or repeated).
        /// Omit to leave unset; pass with no values (`--workspace-ids`) to clear all.
        #[arg(long, num_args = 0..)]
        workspace_ids: Option<Vec<u64>>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Delete a risk register by ID
    Remove {
        /// Risk register ID
        register_id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum FrameworkRequirementAction {
    /// List controls mapped to a framework requirement
    Controls {
        /// Workspace ID
        workspace_id: String,
        /// Framework ID
        framework_id: String,
        /// Requirement ID
        requirement_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
}
