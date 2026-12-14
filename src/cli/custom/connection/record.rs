//! clap types for `drata custom-connection record ...` and `drata
//! custom-connection session ...`: the custom data records of a custom
//! connection's resource, and the sessions that upload them in batches. Zero
//! logic.

use super::super::super::ListArgs;
use clap::{Subcommand, ValueEnum};

/// A custom data session's status (spec `CustomDataSessionStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CustomSessionStatus {
    InProgress,
    Active,
    Canceled,
    Archived,
}

/// What `session run-action` does (spec `SessionActionEnum`).
#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
#[clap(rename_all = "camelCase")]
pub enum CustomSessionActionKind {
    Complete,
    Cancel,
}

#[derive(Subcommand, Debug)]
pub enum CustomRecordAction {
    /// List the custom data records of a resource
    List {
        /// Custom connection ID
        connection_id: String,
        /// Custom resource ID
        resource_id: String,
        /// Only records uploaded in this session
        #[arg(long)]
        session_id: Option<String>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create or update custom data records, matched by each record's `id`
    #[command(after_help = RECORD_UPSERT_HELP)]
    Upsert {
        /// Custom connection ID, or `name:<clientAlias>` (required unless --example)
        #[arg(required_unless_present = "example")]
        connection_id: Option<String>,
        /// Custom resource ID, or `name:<resource name>` (required unless --example)
        #[arg(required_unless_present = "example")]
        resource_id: Option<String>,
        /// Request body `{"data": <record or array of records>}`: inline JSON, @file, or - for stdin
        #[arg(long, required_unless_present = "example")]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Replace one custom data record's data
    Update {
        /// Custom connection ID (required unless --example)
        #[arg(required_unless_present = "example")]
        connection_id: Option<String>,
        /// Custom resource ID (required unless --example)
        #[arg(required_unless_present = "example")]
        resource_id: Option<String>,
        /// Record ID (required unless --example)
        #[arg(required_unless_present = "example")]
        record_id: Option<String>,
        /// Request body `{"data": {...}}`: inline JSON, @file, or - for stdin
        #[arg(long, required_unless_present = "example")]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete one custom data record
    Remove {
        /// Custom connection ID
        connection_id: String,
        /// Custom resource ID
        resource_id: String,
        /// Record ID
        record_id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum CustomSessionAction {
    /// List the upload sessions of a resource
    List {
        /// Custom connection ID
        connection_id: String,
        /// Custom resource ID
        resource_id: String,
        /// Only sessions with this status
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<CustomSessionStatus>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Upload custom data records into a session; they stay inactive until the session completes
    #[command(after_help = SESSION_UPSERT_HELP)]
    Upsert {
        /// Custom connection ID (required unless --example)
        #[arg(required_unless_present = "example")]
        connection_id: Option<String>,
        /// Custom resource ID (required unless --example)
        #[arg(required_unless_present = "example")]
        resource_id: Option<String>,
        /// Your session id (required unless --example)
        #[arg(required_unless_present = "example")]
        session_id: Option<String>,
        /// Request body `{"data": <record or array of records>}`: inline JSON, @file, or - for stdin
        #[arg(long, required_unless_present = "example")]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Complete or cancel a session; complete permanently deletes every record not in it (irreversible)
    #[command(after_help = SESSION_RUN_ACTION_HELP)]
    RunAction {
        /// Custom connection ID (required unless --example)
        #[arg(required_unless_present = "example")]
        connection_id: Option<String>,
        /// Custom resource ID (required unless --example)
        #[arg(required_unless_present = "example")]
        resource_id: Option<String>,
        /// Your session id (required unless --example)
        #[arg(required_unless_present = "example")]
        session_id: Option<String>,
        /// What to do (required unless --data or --example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<CustomSessionActionKind>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}

/// The per-item rule both upserts share is spelled out in each `--help`.
const RECORD_UPSERT_HELP: &str = concat!(
    "--data is the whole request body: {\"data\": {...}} for one record, or {\"data\": [{...}, ...]} \
for many. A record whose id matches an existing record updates it; any other is created. Records \
join the resource's ACTIVE session when one exists.\n\n",
    "The server answers one row per record (one object for a single record): every row prints, and \
the command exits 1 if any row has a statusCode that is not 2xx or an error, or if a row carries \
none of id, statusCode and error (an unknown outcome), or if the response holds fewer rows than \
records sent (`[]` included: the missing records have no outcome)."
);

const SESSION_UPSERT_HELP: &str = concat!(
    "--data is the whole request body: {\"data\": {...}} for one record, or {\"data\": [{...}, ...]} \
for many. The records stay inactive until `session run-action --action complete` activates the \
session; `--action cancel` discards them.\n\n",
    "The server answers one row per record (one object for a single record): every row prints, and \
the command exits 1 if any row has a statusCode that is not 2xx or an error, or if a row carries \
none of id, statusCode and error (an unknown outcome), or if the response holds fewer rows than \
records sent (`[]` included: the missing records have no outcome). Do not complete a session after \
an upsert that exited non-zero."
);

const SESSION_RUN_ACTION_HELP: &str = "\
Irreversible: --action complete activates the session's records and permanently deletes every \
record of the resource that is not part of the session. There is no undo. --action cancel \
cancels the session and discards the records uploaded into it.";
