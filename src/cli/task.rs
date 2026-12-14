//! clap types for `drata task ...`: tasks and the upcoming-task list.

use super::ListArgs;
use clap::{Subcommand, ValueEnum};

/// Fields `task list` sorts by (spec `TasksPublicV2Controller_listTasks` `sort`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum TaskSort {
    CreatedAt,
    UpdatedAt,
    DueDate,
}

/// The one field `task upcoming` sorts by (spec `sort` of the upcoming-tasks list).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum UpcomingTaskSort {
    DueDate,
}

/// Task state filter (the spec's inline `status` enum).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskStatus {
    PastDue,
    Completed,
    Incomplete,
}

/// Task type (spec `TaskTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskType {
    PolicyRenewals,
    Evidence,
    Vendor,
    ExternalEvidence,
    Report,
    General,
    Control,
    Risk,
    ControlApprovals,
    PolicyApprovals,
}

/// Sub-objects a task can expand (spec `expand[]` of the task list and get).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum TaskExpand {
    Assignee,
    CreatedBy,
    Controls,
    Risks,
    Policies,
    Schedule,
}

/// What `task run-action` does (spec `TaskActionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum TaskActionKind {
    Complete,
    Uncomplete,
}

#[derive(Subcommand, Debug)]
pub enum TaskAction {
    /// List tasks in a workspace
    List {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<TaskExpand>,
        /// Only tasks in this state
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<TaskStatus>,
        /// Only tasks assigned to this user ID
        #[arg(long)]
        assignee_id: Option<u64>,
        /// Only tasks created by this user ID
        #[arg(long)]
        created_by_id: Option<u64>,
        /// Only tasks due on or after this date
        #[arg(long)]
        due_date_from: Option<String>,
        /// Only tasks due on or before this date
        #[arg(long)]
        due_date_to: Option<String>,
        /// Only tasks linked to this control ID
        #[arg(long)]
        control_id: Option<u64>,
        /// Only tasks of this type
        #[arg(long, value_enum, ignore_case = true)]
        task_type: Option<TaskType>,
        /// Only tasks whose title contains this text
        #[arg(long)]
        title: Option<String>,
        /// Only tasks whose description contains this text
        #[arg(long)]
        description: Option<String>,
        #[command(flatten)]
        list: ListArgs<TaskSort>,
    },
    /// Create a task
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Task title, max 255 chars (required unless --configuration-id, --data or --example)
        #[arg(long)]
        title: Option<String>,
        /// Due date, YYYY-MM-DD (required unless --data or --example)
        #[arg(long)]
        due_date: Option<String>,
        /// Task description, max 768 chars
        #[arg(long)]
        description: Option<String>,
        /// User ID to assign the task to
        #[arg(long)]
        assignee_id: Option<u64>,
        /// Task type (the server defaults to GENERAL)
        #[arg(long, value_enum, ignore_case = true)]
        task_type: Option<TaskType>,
        /// Create the task from one occurrence of a recurring task: the
        /// `configurationId` of `task upcoming`; `--due-date` picks the
        /// occurrence and no other field may be sent
        #[arg(long)]
        configuration_id: Option<u64>,
        /// Control IDs to link (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        control_id: Option<Vec<u64>>,
        /// Policy IDs to link (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        policy_id: Option<Vec<u64>>,
        /// Risk IDs to link (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        risk_id: Option<Vec<u64>>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Get one task
    Get {
        /// Workspace ID
        workspace_id: String,
        /// Task ID
        task_id: String,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<TaskExpand>,
    },
    /// Update a task
    Update {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Task ID (required unless --example)
        #[arg(required_unless_present = "example")]
        task_id: Option<String>,
        /// New title
        #[arg(long)]
        title: Option<String>,
        /// New due date, YYYY-MM-DD
        #[arg(long)]
        due_date: Option<String>,
        /// New description
        #[arg(long, conflicts_with = "clear_description")]
        description: Option<String>,
        /// Clear the description (sends `description: null`)
        #[arg(long)]
        clear_description: bool,
        /// User ID to assign the task to
        #[arg(long, conflicts_with = "clear_assignee_id")]
        assignee_id: Option<u64>,
        /// Unassign the task (sends `assigneeId: null`)
        #[arg(long)]
        clear_assignee_id: bool,
        /// Control IDs to link (space-separated or repeated); omit to leave the links alone
        #[arg(long, num_args = 1..)]
        control_id: Option<Vec<u64>>,
        /// Policy IDs to link, replacing every existing link (space-separated or repeated);
        /// pass with no values (`--policy-id`) to clear
        #[arg(long, num_args = 0..)]
        policy_id: Option<Vec<u64>>,
        /// Risk IDs to link, replacing every existing link (space-separated or repeated);
        /// pass with no values (`--risk-id`) to clear
        #[arg(long, num_args = 0..)]
        risk_id: Option<Vec<u64>>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Mark a task complete or incomplete
    RunAction {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Task ID (required unless --example)
        #[arg(required_unless_present = "example")]
        task_id: Option<String>,
        /// What to do (required unless --data or --example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<TaskActionKind>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// List upcoming tasks, including each recurring task's next occurrences
    Upcoming {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Only tasks in this state
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<TaskStatus>,
        /// Only tasks of this type
        #[arg(long, value_enum, ignore_case = true)]
        task_type: Option<TaskType>,
        /// Only tasks due on or after this date
        #[arg(long)]
        due_date_from: Option<String>,
        /// Only tasks due on or before this date
        #[arg(long)]
        due_date_to: Option<String>,
        #[command(flatten)]
        list: ListArgs<UpcomingTaskSort>,
    },
}
