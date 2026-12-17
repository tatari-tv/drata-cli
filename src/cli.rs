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
mod control;
mod custom;
mod device;
mod document;
mod event;
mod evidence;
mod exclusion;
mod framework;
mod identity;
mod list;
mod monitor;
mod personnel;
mod policy;
mod register;
mod risk;
mod safebase;
mod task;
mod ticket;
mod upload;
mod user;
mod vendor;
pub use access::*;
pub use asset::*;
pub use audit::*;
pub use connection::*;
pub use control::*;
pub use custom::*;
pub use device::*;
pub use document::*;
pub use event::*;
pub use evidence::*;
pub use exclusion::*;
pub use framework::*;
pub use identity::*;
pub use list::*;
pub use monitor::*;
pub use personnel::*;
pub use policy::*;
pub use register::*;
pub use risk::*;
pub use safebase::*;
pub use task::*;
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
                  DRATA_NO_RETRY_429=1 is --no-retry-429.\n\
                  DRATA_REQUESTS_PER_MINUTE=<N> is --requests-per-minute <N>.\n\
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

    /// Fail at once on an HTTP 429, naming its Retry-After, instead of
    /// sleeping and retrying (env DRATA_NO_RETRY_429)
    #[arg(long = "no-retry-429", global = true)]
    pub no_retry_429: bool,

    /// Requests per minute this host's drata processes share, per backend
    /// and region, 1 to 500 (env DRATA_REQUESTS_PER_MINUTE; default 250)
    #[arg(
        long = "requests-per-minute",
        global = true,
        value_parser = clap::value_parser!(u32).range(1..=i64::from(crate::client::budget::MAX_REQUESTS_PER_MINUTE))
    )]
    pub requests_per_minute: Option<u32>,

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
    /// List, create, update and delete vendor types
    VendorType {
        #[command(subcommand)]
        action: VendorTypeAction,
    },
    /// List, get, create, update and delete vendor assessment criteria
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
    /// Manage risks in a risk register, their notes, library, stats and reports
    Risk {
        #[command(subcommand)]
        action: RiskAction,
    },
    /// List, create and delete risk categories
    RiskCategory {
        #[command(subcommand)]
        action: RiskCategoryAction,
    },
    /// Read the risk scoring settings
    RiskSettings {
        #[command(subcommand)]
        action: RiskSettingsAction,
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
    /// Record manual background checks (irreversible)
    BackgroundCheck {
        #[command(subcommand)]
        action: BackgroundCheckAction,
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
    /// Manage Custom Connections, their HRIS identities, devices, data records and sessions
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
    /// List, create, update and complete tasks, and list upcoming tasks
    Task {
        #[command(subcommand)]
        action: TaskAction,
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
    /// List and inspect users and roles; list and acknowledge their assigned policies
    User {
        #[command(subcommand)]
        action: UserAction,
    },
    /// Inspect monitoring tests in a workspace
    Monitor {
        #[command(subcommand)]
        action: MonitorAction,
    },
    /// Audits: create, list, personnel and request owners; audit requests, their
    /// controls, evidence and evidence analysis; DCF suggestions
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
    /// List and inspect events, and render one as a PDF through a download job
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

/// Sub-collections `workspace list` can expand (spec `WorkspaceExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum WorkspaceExpand {
    Frameworks,
    PersonnelScope,
}

#[derive(Subcommand, Debug)]
pub enum WorkspaceAction {
    /// List all workspaces
    List {
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<WorkspaceExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
}
