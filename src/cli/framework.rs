//! clap types for `drata framework ...`: frameworks, their requirements and
//! the framework tags controls and requirements filter on.

use super::ListArgs;
use clap::{Args, Subcommand, ValueEnum};

/// A framework tag (spec `FrameworkTagEnum`; the inline enum of
/// `control requirements --framework-tag` holds the same values).
#[derive(ValueEnum, Clone, Debug)]
pub enum FrameworkTag {
    #[value(name = "NONE")]
    NoTag,
    #[value(name = "SOC_2")]
    Soc2,
    #[value(name = "ISO27001")]
    Iso27001,
    #[value(name = "CCPA")]
    Ccpa,
    #[value(name = "GDPR")]
    Gdpr,
    #[value(name = "HIPAA")]
    Hipaa,
    #[value(name = "PCI")]
    Pci,
    #[value(name = "SCF")]
    Scf,
    #[value(name = "NIST80053")]
    Nist80053,
    #[value(name = "NISTCSF")]
    Nistcsf,
    #[value(name = "CMMC")]
    Cmmc,
    #[value(name = "NIST800171")]
    Nist800171,
    #[value(name = "MSSSPA")]
    Mssspa,
    #[value(name = "FFIEC")]
    Ffiec,
    #[value(name = "ISO27701")]
    Iso27701,
    #[value(name = "COBIT")]
    Cobit,
    #[value(name = "SOX_ITGC")]
    SoxItgc,
    #[value(name = "ISO270012022")]
    Iso270012022,
    #[value(name = "CCM")]
    Ccm,
    #[value(name = "CYBER_ESSENTIALS")]
    CyberEssentials,
    #[value(name = "ISO270172015")]
    Iso270172015,
    #[value(name = "ISO270182019")]
    Iso270182019,
    #[value(name = "FEDRAMP")]
    Fedramp,
    #[value(name = "NISTAI")]
    Nistai,
    #[value(name = "PCI4")]
    Pci4,
    #[value(name = "NISTCSF2")]
    Nistcsf2,
    #[value(name = "NIS2")]
    Nis2,
    #[value(name = "DORA")]
    Dora,
    #[value(name = "ISO420012023")]
    Iso420012023,
    #[value(name = "DRATA_ESSENTIALS")]
    DrataEssentials,
    #[value(name = "NIST800171R3")]
    Nist800171r3,
    #[value(name = "CIS8")]
    Cis8,
    #[value(name = "CYBER_ESSENTIALS_32")]
    CyberEssentials32,
    #[value(name = "FEDRAMP20X")]
    Fedramp20x,
    #[value(name = "HITRUST")]
    Hitrust,
    #[value(name = "MSSSPA11")]
    Mssspa11,
    #[value(name = "ESSENTIAL_EIGHT")]
    EssentialEight,
    #[value(name = "NYDFS")]
    Nydfs,
    #[value(name = "TISAX")]
    Tisax,
    #[value(name = "ISO270182025")]
    Iso270182025,
    #[value(name = "CCPA2026")]
    Ccpa2026,
    #[value(name = "ISO277012025")]
    Iso277012025,
    #[value(name = "CPS230")]
    Cps230,
    #[value(name = "CYFUN")]
    Cyfun,
    #[value(name = "AIUC_1")]
    Aiuc1,
    #[value(name = "EU_CRA")]
    EuCra,
    #[value(name = "AIUC_1_26Q3")]
    Aiuc126q3,
    #[value(name = "AIUC_1_26Q4")]
    Aiuc126q4,
    #[value(name = "ISO270172026")]
    Iso270172026,
    #[value(name = "CUSTOM")]
    Custom,
    #[value(name = "ALL")]
    All,
}

/// Sub-collections `framework requirements` can expand (spec
/// `FrameworkRequirementsExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum FrameworkRequirementsExpand {
    Controls,
    CustomFields,
    Framework,
}

/// The body fields of a custom framework, shared by create and update.
#[derive(Args, Clone, Debug, Default)]
pub struct FrameworkBodyArgs {
    /// Framework display name
    #[arg(long)]
    pub name: Option<String>,
    /// Short label shown as a pill/badge in the UI
    #[arg(long)]
    pub short_name: Option<String>,
    /// Framework description
    #[arg(long)]
    pub description: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum FrameworkAction {
    /// List frameworks in a workspace
    List {
        /// Workspace ID
        workspace_id: String,
        /// Only frameworks whose name contains this text
        #[arg(long)]
        name: Option<String>,
        /// Leave out these framework IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        exclude_id: Vec<u64>,
        /// Only frameworks that are (true) or are not (false) ready
        #[arg(long)]
        ready: Option<bool>,
        /// Only frameworks that are (true) or are not (false) enabled
        #[arg(long)]
        enabled: Option<bool>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a custom framework
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        #[command(flatten)]
        body: FrameworkBodyArgs,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a custom framework
    Update {
        /// Workspace ID
        workspace_id: String,
        /// Framework ID
        framework_id: String,
        #[command(flatten)]
        body: FrameworkBodyArgs,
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
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<FrameworkRequirementsExpand>,
        /// Only requirements that are (true) or are not (false) ready
        #[arg(long)]
        ready: Option<bool>,
        /// Only requirements that are (true) or are not (false) in scope (not archived)
        #[arg(long)]
        in_scope: Option<bool>,
        /// Leave out these requirement IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        exclude_id: Vec<u64>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// A single framework requirement
    Requirement {
        #[command(subcommand)]
        action: FrameworkRequirementAction,
    },
}

/// The body flags of one framework requirement, shared by create and update.
#[derive(Args, Clone, Debug, Default)]
pub struct RequirementBodyArgs {
    /// Unique code within the framework, max 191 chars (create: required unless --data or --example)
    #[arg(long)]
    pub code: Option<String>,
    /// Name, max 30000 chars (create: required unless --data or --example)
    #[arg(long)]
    pub name: Option<String>,
    /// Description, max 30000 chars
    #[arg(long)]
    pub description: Option<String>,
    /// Category label, max 191 chars
    #[arg(long)]
    pub category: Option<String>,
    /// Additional information, max 30000 chars
    #[arg(long)]
    pub additional_info: Option<String>,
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
    /// List requirements across every framework in a workspace (superseded by `framework requirements`)
    List {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<FrameworkRequirementsExpand>,
        /// Only requirements that are (true) or are not (false) ready
        #[arg(long)]
        ready: Option<bool>,
        /// Only requirements that are (true) or are not (false) in scope (not archived)
        #[arg(long)]
        in_scope: Option<bool>,
        /// Only requirements of these framework tags (space-separated or repeated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        framework_tag: Vec<FrameworkTag>,
        /// Leave out these requirement IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        exclude_id: Vec<u64>,
        /// Only requirements of the framework with this slug
        #[arg(long)]
        framework_slug: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create one requirement on a custom framework, or several with --data
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Framework ID (required unless --example)
        #[arg(required_unless_present = "example")]
        framework_id: Option<String>,
        #[command(flatten)]
        body: RequirementBodyArgs,
        /// Control IDs to map to the requirement (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        control_id: Option<Vec<u64>>,
        /// The whole body, `{"data": [{"code", "name", ...}, ...]}`: inline JSON, @file, or - for
        /// stdin; the requirement flags conflict with it
        #[arg(
            long,
            conflicts_with_all = ["code", "name", "description", "category", "additional_info", "control_id"]
        )]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a custom framework's requirement
    Update {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Framework ID (required unless --example)
        #[arg(required_unless_present = "example")]
        framework_id: Option<String>,
        /// Requirement ID (required unless --example)
        #[arg(required_unless_present = "example")]
        requirement_id: Option<String>,
        #[command(flatten)]
        body: RequirementBodyArgs,
        /// Control IDs to map, replacing every existing mapping (space-separated or repeated);
        /// pass with no values (`--control-id`) to clear them all
        #[arg(long, num_args = 0..)]
        control_id: Option<Vec<u64>>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its
        /// keys (custom field values ride here as `customFields`)
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Set a requirement's custom field values by requirement ID alone (superseded by `framework requirement update`)
    UpdateLegacy {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Requirement ID (required unless --example)
        #[arg(required_unless_present = "example")]
        requirement_id: Option<String>,
        /// Request body, `{"customFields": [...]}`: inline JSON, @file, or - for stdin
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}
