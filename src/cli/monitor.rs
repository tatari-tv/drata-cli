//! clap types for `drata monitor ...`: monitoring tests, their custom-test
//! recipes, retests, exclusions and codebase exclusions.

use super::{ListArgs, MonitorTicketAction, SortArgs};
use clap::{Args, Subcommand, ValueEnum};

/// A test's result status (spec `CheckResultStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CheckResultStatus {
    Ready,
    Passed,
    Failed,
    Error,
    Preaudit,
}

/// A test's system status (spec `CheckStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CheckStatus {
    Unused,
    New,
    Enabled,
    Disabled,
    Testing,
}

/// The check type of a test's monitor instances (spec `CheckTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CheckType {
    Policy,
    InDrata,
    Agent,
    Infrastructure,
    VersionControl,
    Identity,
    Ticketing,
    Hris,
    Observability,
    Custom,
}

/// Where a test comes from (spec `TestSourceEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TestSource {
    Drata,
    Custom,
    External,
    Acorn,
    DrataLibrary,
}

/// Sub-collections `monitor list` and `monitor get` can expand (spec
/// `MonitorExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum MonitorExpand {
    Controls,
    MonitorInstances,
    DisablingUser,
}

/// Sub-collections `monitor failures` and `monitor passes` can expand (spec
/// `MonitorTestFailureExpandEnum` and `MonitorTestPassExpandEnum`, the same
/// value).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum MonitorResultExpand {
    Tags,
}

/// Sub-collections `monitor exclusions` can expand (spec
/// `MonitorExclusionExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum MonitorExclusionExpand {
    Connection,
    ExclusionDesignator,
}

/// The two ids every per-test verb addresses.
#[derive(Args, Clone, Debug)]
pub struct MonitorTestIds {
    /// Workspace ID
    pub workspace_id: String,
    /// Test ID
    pub test_id: String,
}

/// The same ids, optional in clap only so `--example` runs without them.
#[derive(Args, Clone, Debug)]
pub struct ExampleMonitorTestIds {
    /// Workspace ID
    #[arg(required_unless_present = "example")]
    pub workspace_id: Option<String>,
    /// Test ID
    #[arg(required_unless_present = "example")]
    pub test_id: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum MonitorAction {
    /// List monitoring tests in a workspace
    List {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Filter on draft state (true or false)
        #[arg(long)]
        draft: Option<bool>,
        /// Filter by test name (prefix, case-insensitive)
        #[arg(long)]
        name: Option<String>,
        /// Only tests with this result status
        #[arg(long, value_enum, ignore_case = true)]
        check_result_status: Option<CheckResultStatus>,
        /// Only tests with this system status
        #[arg(long, value_enum, ignore_case = true)]
        check_status: Option<CheckStatus>,
        /// Only tests whose monitor instances are of this check type
        #[arg(long = "type", value_enum, ignore_case = true)]
        check_type: Option<CheckType>,
        /// Only tests from this source (DRATA built-in, CUSTOM user-created, ...)
        #[arg(long, value_enum, ignore_case = true)]
        test_source: Option<TestSource>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<MonitorExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a monitoring test by ID
    Get {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<MonitorExpand>,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Update a monitoring test
    Update {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Display name for the test
        #[arg(long)]
        name: Option<String>,
        /// Enable or disable the test
        #[arg(long)]
        enabled: Option<bool>,
        /// Description
        #[arg(long, conflicts_with = "clear_description")]
        description: Option<String>,
        /// Clear the description (sends `description: null`)
        #[arg(long)]
        clear_description: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// List exclusions for a monitoring test
    Exclusions {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Only exclusions of this target resource ID
        #[arg(long)]
        target_id: Option<String>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<MonitorExclusionExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// List recent failures for a monitoring test; prints `{data, lastCheck}`
    Failures {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Include excluded failures (each item's `status` says OPEN or EXCLUDED)
        #[arg(long)]
        include_exclusions: bool,
        /// Sub-collections to expand (space-separated; `tags` adds cloud resource tags)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<MonitorResultExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// List recent passes for a monitoring test; prints `{data, lastCheck}`
    Passes {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Sub-collections to expand (space-separated; `tags` adds cloud resource tags)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<MonitorResultExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Tickets linked to a monitoring test
    Ticket {
        #[command(subcommand)]
        action: MonitorTicketAction,
    },
    /// Create a custom monitoring test (saved as a draft) over Custom Connection data
    Create {
        /// Workspace ID
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Test name (required unless --data/--example)
        #[arg(long)]
        name: Option<String>,
        /// What the test checks, saved as the description of the evidence it collects
        #[arg(long)]
        description: Option<String>,
        /// Custom Connection IDs the test runs against when the recipe's allConnections is false (space-separated)
        #[arg(long, num_args = 1..)]
        connection_id: Vec<u64>,
        /// The recipe (test logic) as a JSON object: inline, @file, or - for stdin (required unless --data/--example)
        #[arg(long)]
        recipe: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Check a custom test recipe against the workspace's Custom Connections; saves nothing, exits 1 when invalid
    ValidateRecipe {
        /// Workspace ID
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// The recipe as a JSON object: inline, @file, or - for stdin (required unless --data/--example)
        #[arg(long)]
        recipe: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; --recipe, when given, overwrites its `recipe`
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Replace the recipe of a custom test draft; the test ID may be `name:<exact draft name>`
    Recipe {
        #[command(flatten)]
        ids: ExampleMonitorTestIds,
        /// Custom Connection IDs the test runs against when the recipe's allConnections is false (space-separated)
        #[arg(long, num_args = 1..)]
        connection_id: Vec<u64>,
        /// The replacement recipe as a JSON object: inline, @file, or - for stdin (required unless --data/--example)
        #[arg(long)]
        recipe: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Run a monitoring test now; fails without retrying on 409 (a run in flight) or 429 (post-run cooldown)
    Retest(MonitorTestIds),
    /// Create and delete exclusions of a monitoring test's failures
    Exclusion {
        #[command(subcommand)]
        action: MonitorExclusionAction,
    },
    /// List, create and delete the codebase exclusions of a codebase monitoring test
    CodebaseExclusion {
        #[command(subcommand)]
        action: MonitorCodebaseExclusionAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum MonitorExclusionAction {
    /// Exclude failures of a monitoring test, with a reason; prints every item, exits 1 if any failed
    Create {
        #[command(flatten)]
        ids: ExampleMonitorTestIds,
        /// Why the failures are excluded, applied to every one (required unless --data/--example)
        #[arg(long)]
        reason: Option<String>,
        /// A failure as two values: <id> <connection-id> from `monitor failures`; `null` when its
        /// connectionId is null. Repeatable, 300 at most
        #[arg(
            long = "failure",
            num_args = 2,
            value_names = ["ID", "CONNECTION_ID"],
            action = clap::ArgAction::Append
        )]
        failures: Vec<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete exclusions by ID so their failures count again; prints every item, exits 1 if any failed
    Remove {
        #[command(flatten)]
        ids: MonitorTestIds,
        /// Exclusion IDs from `monitor exclusions` (space-separated, 300 at most; required unless --data)
        #[arg(long, num_args = 1.., required_unless_present = "data")]
        exclusion_id: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
}

/// Sub-collections `monitor codebase-exclusion list` can expand (spec
/// `MonitorCodebaseExclusionExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum CodebaseExclusionExpand {
    ExclusionDesignator,
}

#[derive(Subcommand, Debug)]
pub enum MonitorCodebaseExclusionAction {
    /// List the codebase exclusions of a codebase monitoring test
    List {
        #[command(flatten)]
        ids: MonitorTestIds,
        /// Filter by Code Repository name (e.g. example-org/example-repo)
        #[arg(long)]
        repository_name: Option<String>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<CodebaseExclusionExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Exclude findings of a codebase monitoring test, with a reason; prints every item, exits 1 if any failed
    Create {
        #[command(flatten)]
        ids: ExampleMonitorTestIds,
        /// Why the findings are excluded, applied to every one (required unless --data/--example)
        #[arg(long)]
        reason: Option<String>,
        /// findingId values from `monitor failures` (space-separated, 300 at most)
        #[arg(long, num_args = 1..)]
        finding_id: Vec<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete codebase exclusions by ID so their findings count again; prints every item, exits 1 if any failed
    Remove {
        #[command(flatten)]
        ids: MonitorTestIds,
        /// Codebase exclusion IDs from `monitor codebase-exclusion list` (space-separated, 300 at most; required unless --data)
        #[arg(long, num_args = 1.., required_unless_present = "data")]
        exclusion_id: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
}
