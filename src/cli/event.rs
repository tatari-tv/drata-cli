//! clap types for `drata event ...`.
//!
//! `--type` takes the spec's `EventTypeEnum` (over 900 values) through
//! `EventTypeParser`, which reads the values from the embedded spec instead of
//! a hand-copied enum: a spec refresh that adds event types adds them here.

use super::{CreatedAtSort, ListArgs, SortArgs};
use clap::builder::{PossibleValue, TypedValueParser};
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{ArgGroup, Subcommand, ValueEnum};
use std::ffi::OsStr;
use std::path::PathBuf;

/// Sub-collections an event read can expand (spec `EventExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum EventExpand {
    Connection,
    Issues,
    Metadata,
    TestId,
    TestName,
    User,
}

/// Where an event came from (spec `EventSourceEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EventSource {
    App,
    Autopilot,
    PublicApi,
    VendorQuestionnaire,
    Scheduled,
    Workflow,
    DrataPolicy,
    AuditAgent,
    DrataMigration,
}

/// An event's category (spec `EventCategoryEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EventCategory {
    Autopilot,
    Agent,
    Policy,
    Personnel,
    Report,
    Vendor,
    Asset,
    Company,
    Assessment,
    Audit,
    Monitor,
    User,
    Connection,
    Grc,
    Mdm,
    Questionnaire,
    Device,
    TrustPages,
    TrustCenterPrivateAccess,
    Risk,
    CompanyNotification,
    CustomFrameworks,
    MultipleProductSupport,
    PublicApiKey,
    ServiceProvider,
    Task,
    AutopilotRecipeSchedule,
    Resync,
    Evidence,
    AutopilotRecipe,
    AccessReview,
    DocumentScanned,
    CloudStorage,
    VendorProfile,
    Codebase,
    ExceptionManagement,
    Workflows,
    CustomConnection,
    TrustCenterReports,
    OutboundWebhooks,
    SafebaseMigration,
    TrustAccessRequest,
    SafebaseOnboarding,
}

/// The spec schema `--type` takes.
const EVENT_TYPE_SCHEMA: &str = "EventTypeEnum";

/// `EventTypeEnum` values from the embedded spec, in spec order. Empty when the
/// spec cannot be read, which makes every `--type` value an error.
fn event_types() -> Vec<&'static str> {
    let Ok(spec) = crate::backend::Backend::Drata.spec() else {
        return Vec::new();
    };
    spec.pointer(&format!("/components/schemas/{EVENT_TYPE_SCHEMA}/enum"))
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect()
}

/// Parses `--type` against the spec's `EventTypeEnum`, case-insensitively,
/// to the spec's spelling. Its possible values are the spec's values.
#[derive(Clone, Copy, Debug, Default)]
pub struct EventTypeParser;

impl TypedValueParser for EventTypeParser {
    type Value = String;

    fn parse_ref(&self, cmd: &clap::Command, arg: Option<&clap::Arg>, value: &OsStr) -> Result<String, clap::Error> {
        let raw = value.to_string_lossy();
        if let Some(found) = event_types().into_iter().find(|v| v.eq_ignore_ascii_case(&raw)) {
            return Ok(found.to_string());
        }
        let mut err = clap::Error::new(ErrorKind::InvalidValue).with_cmd(cmd);
        if let Some(arg) = arg {
            err.insert(ContextKind::InvalidArg, ContextValue::String(arg.to_string()));
        }
        err.insert(ContextKind::InvalidValue, ContextValue::String(raw.into_owned()));
        Err(err)
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        Some(Box::new(event_types().into_iter().map(PossibleValue::new)))
    }
}

#[derive(Subcommand, Debug)]
pub enum EventAction {
    /// List events; narrow with a date range, or the whole tenant pages through
    List {
        /// Only events of this type (the spec's `EventTypeEnum`, e.g. POLICY_DOWNLOADED;
        /// case-insensitive)
        #[arg(long = "type", value_parser = EventTypeParser, hide_possible_values = true)]
        event_type: Option<String>,
        /// Only events from this source
        #[arg(long, value_enum, ignore_case = true)]
        source: Option<EventSource>,
        /// Only events in this category
        #[arg(long, value_enum, ignore_case = true)]
        category: Option<EventCategory>,
        /// Only events of this connection ID
        #[arg(long, conflicts_with = "no_connection")]
        connection_id: Option<u64>,
        /// Only events with no connection (sends `connectionId` blank)
        #[arg(long)]
        no_connection: bool,
        /// Only events of this user ID
        #[arg(long, conflicts_with = "no_user")]
        user_id: Option<u64>,
        /// Only events with no user (sends `userId` blank)
        #[arg(long)]
        no_user: bool,
        /// Only events of this workspace ID
        #[arg(long)]
        workspace_id: Option<u64>,
        /// Only events created at or after this RFC 3339 date-time
        #[arg(long)]
        created_at_start: Option<String>,
        /// Only events created at or before this RFC 3339 date-time
        #[arg(long)]
        created_at_end: Option<String>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<EventExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Stop after this many items (pages stop as soon as it is reached)
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..), conflicts_with = "count")]
        limit: Option<u64>,
        #[command(flatten)]
        list: ListArgs<CreatedAtSort>,
    },
    /// Get an event by ID
    Get {
        /// Event ID
        event_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<EventExpand>,
        // The spec declares `sort` and `sortDir` on this op, so they are passed through.
        #[command(flatten)]
        order: SortArgs,
    },
    /// Generate an event's PDF as a background job, poll it, and save the result
    DownloadJob {
        #[command(subcommand)]
        action: EventDownloadJobAction,
    },
}

/// The default `--timeout` of `event download-job create --wait | --save`, in seconds.
pub const DOWNLOAD_JOB_TIMEOUT_SECS: u64 = 300;

const DOWNLOAD_JOB_CREATE_HELP: &str = "Creating a job is a POST, so it needs a write-enabled key (--allow-writes).\n\n\
--wait polls the job every 2 seconds until its status is Completed or Failed, printing each status on \
stderr. --save <PATH> implies --wait, then downloads the PDF from the job's signed `result` URL (valid 10 \
minutes) into PATH, never sending the Drata key to that URL. --timeout is one deadline across every poll \
and any rate-limit wait; on expiry the command exits 1 naming the job id, which `event download-job get` \
reads later. A Failed job exits 1.";

const DOWNLOAD_JOB_GET_HELP: &str = "--save <PATH> downloads the PDF from the job's signed `result` URL \
(valid 10 minutes) into PATH, never sending the Drata key to that URL. A job that is not Completed exits 1 \
naming its status.";

#[derive(Subcommand, Debug)]
pub enum EventDownloadJobAction {
    /// Start a job that renders an event as a PDF; --wait polls it, --save downloads it
    #[command(
        after_help = DOWNLOAD_JOB_CREATE_HELP,
        group(ArgGroup::new("waiting").args(["wait", "save"]).multiple(true))
    )]
    Create {
        /// Event ID
        event_id: String,
        /// Poll the job every 2 seconds until it is Completed or Failed
        #[arg(long)]
        wait: bool,
        /// Download the finished PDF to this path (implies --wait)
        #[arg(long)]
        save: Option<PathBuf>,
        /// Overwrite the --save path if it exists
        #[arg(long, requires = "save")]
        force: bool,
        /// Seconds to wait for the job, across every poll (with --wait or --save)
        #[arg(long, requires = "waiting", value_parser = clap::value_parser!(u64).range(1..))]
        timeout: Option<u64>,
    },
    /// Get a PDF download job's status; --save downloads a Completed job's PDF
    #[command(after_help = DOWNLOAD_JOB_GET_HELP)]
    Get {
        /// Event ID
        event_id: String,
        /// Job ID, from `event download-job create`
        job_id: String,
        /// Download the PDF to this path (the job must be Completed)
        #[arg(long)]
        save: Option<PathBuf>,
        /// Overwrite the --save path if it exists
        #[arg(long, requires = "save")]
        force: bool,
    },
}
