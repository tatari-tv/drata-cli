//! clap types for `drata control|risk|monitor ticket` and `drata
//! ticketing-connection`.
//!
//! The three parents share verbs (`list | link | unlink | create`) and one
//! implementation (`src/resources/ticket.rs`). They differ in their positional
//! ids, so each parent has its own enum. Monitoring tests also have `get`, the
//! one parent whose ticket can be read by id. `ticketing-connection` lists the
//! connections, projects, issue types, fields, lists and teams a `ticket
//! create` names.

use super::ListArgs;
use clap::{Args, Subcommand, ValueEnum};

/// Where `ticket create` finds the field names and types it takes.
const FIELD_HELP: &str = "Field names, types and which are required come from \
    `drata ticketing-connection issue-type-fields <CONNECTION_ID> <ISSUE_TYPE_ID>`; \
    the connection, project, list and team ids from the other `ticketing-connection` verbs.";

/// Flags for `ticket create`. `--data` is the starting body; each flag given
/// overwrites its key.
#[derive(Args, Debug)]
pub struct TicketCreateArgs {
    /// Connected ticketing-system connection ID (`drata ticketing-connection list`)
    #[arg(long)]
    pub connection_id: Option<u64>,
    /// Project ID in the ticketing system (`drata ticketing-connection projects`)
    #[arg(long)]
    pub project_id: Option<String>,
    /// Issue type ID in the ticketing system (`drata ticketing-connection issue-types`)
    #[arg(long)]
    pub issue_type_id: Option<String>,
    /// List ID in the ticketing system (`drata ticketing-connection lists`)
    #[arg(long)]
    pub list_id: Option<String>,
    /// Team ID in the ticketing system (`drata ticketing-connection teams`)
    #[arg(long)]
    pub team_id: Option<String>,
    /// A ticket field as three values: <field> <type> <value>. Repeatable
    #[arg(long = "field", num_args = 3, value_names = ["FIELD", "TYPE", "VALUE"], action = clap::ArgAction::Append)]
    pub fields: Vec<String>,
    /// Monitoring tests only: fill the ticket body from the failing test result
    #[arg(long)]
    pub use_rich_content: bool,
    /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
    #[arg(long)]
    pub data: Option<String>,
    /// Print a JSON skeleton and exit (no API call)
    #[arg(long)]
    pub example: bool,
}

#[derive(Subcommand, Debug)]
pub enum ControlTicketAction {
    /// List tickets linked to a control
    List {
        /// Workspace ID
        workspace_id: String,
        /// Control ID
        control_id: String,
        /// Filter on completion state (true or false)
        #[arg(long)]
        done: Option<bool>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Link an existing ticket to a control by URL
    Link {
        /// Workspace ID
        workspace_id: String,
        /// Control ID
        control_id: String,
        /// URL of an existing ticket in the connected ticketing system; Drata
        /// resolves the provider from the URL (required unless --data carries `ticketUrl`)
        #[arg(required_unless_present = "data")]
        ticket_url: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; the URL, when given, overwrites its `ticketUrl`
        #[arg(long)]
        data: Option<String>,
    },
    /// Unlink a ticket from a control
    Unlink {
        /// Workspace ID
        workspace_id: String,
        /// Control ID
        control_id: String,
        /// Drata ticket ID
        ticket_id: String,
    },
    /// Create a ticket in the connected ticketing system and link it to a control
    #[command(after_help = FIELD_HELP)]
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Control ID (required unless --example)
        #[arg(required_unless_present = "example")]
        control_id: Option<String>,
        #[command(flatten)]
        args: TicketCreateArgs,
    },
}

#[derive(Subcommand, Debug)]
pub enum RiskTicketAction {
    /// List tickets linked to a risk
    List {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Filter on completion state (true or false)
        #[arg(long)]
        done: Option<bool>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Link an existing ticket to a risk by URL
    Link {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// URL of an existing ticket in the connected ticketing system; Drata
        /// resolves the provider from the URL (required unless --data carries `ticketUrl`)
        #[arg(required_unless_present = "data")]
        ticket_url: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; the URL, when given, overwrites its `ticketUrl`
        #[arg(long)]
        data: Option<String>,
    },
    /// Unlink a ticket from a risk
    Unlink {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Drata ticket ID
        ticket_id: String,
    },
    /// Create a ticket in the connected ticketing system and link it to a risk
    #[command(after_help = FIELD_HELP)]
    Create {
        /// Risk register ID (required unless --example)
        #[arg(required_unless_present = "example")]
        register_id: Option<String>,
        /// Risk ID (required unless --example)
        #[arg(required_unless_present = "example")]
        risk_id: Option<String>,
        #[command(flatten)]
        args: TicketCreateArgs,
    },
}

#[derive(Subcommand, Debug)]
pub enum MonitorTicketAction {
    /// List tickets linked to a monitoring test
    List {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Filter on completion state (true or false)
        #[arg(long)]
        done: Option<bool>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one ticket linked to a monitoring test
    Get {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Drata ticket ID, or the ticket key in the connected system as
        /// `externalTicketId:<KEY>` (e.g. `externalTicketId:ENG-42`)
        ticket_id: String,
    },
    /// Link an existing ticket to a monitoring test by URL
    Link {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// URL of an existing ticket in the connected ticketing system; Drata
        /// resolves the provider from the URL (required unless --data carries `ticketUrl`)
        #[arg(required_unless_present = "data")]
        ticket_url: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; the URL, when given, overwrites its `ticketUrl`
        #[arg(long)]
        data: Option<String>,
    },
    /// Unlink a ticket from a monitoring test
    Unlink {
        /// Workspace ID
        workspace_id: String,
        /// Test ID
        test_id: String,
        /// Drata ticket ID, or the ticket key in the connected system as
        /// `externalTicketId:<KEY>` (e.g. `externalTicketId:ENG-42`)
        ticket_id: String,
    },
    /// Create a ticket in the connected ticketing system and link it to a monitoring test
    #[command(after_help = FIELD_HELP)]
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// Test ID (required unless --example)
        #[arg(required_unless_present = "example")]
        test_id: Option<String>,
        #[command(flatten)]
        args: TicketCreateArgs,
    },
}

/// Spec `TicketingListDirectoryTypePublicV2Enum`.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
#[clap(rename_all = "camelCase")]
pub enum TicketingListDirectoryType {
    FolderlessList,
    FolderList,
}

#[derive(Subcommand, Debug)]
pub enum TicketingConnectionAction {
    /// List every ticketing connection a ticket can be created through
    List,
    /// List the issue types a connection's project accepts
    IssueTypes {
        /// Ticketing connection ID
        connection_id: u64,
        /// Project ID in the ticketing system
        #[arg(long)]
        project_id: Option<String>,
        /// Project name in the ticketing system
        #[arg(long)]
        project_name: Option<String>,
        /// Workspace ID in the ticketing system
        #[arg(long)]
        external_workspace_id: Option<String>,
    },
    /// List the fields an issue type offers: names, types and which are required by `ticket create`
    IssueTypeFields {
        /// Ticketing connection ID
        connection_id: u64,
        /// Issue type ID in the ticketing system
        issue_type_id: String,
        /// Project ID in the ticketing system
        #[arg(long)]
        project_id: Option<String>,
        /// Project name in the ticketing system
        #[arg(long)]
        project_name: Option<String>,
        /// List ID in the ticketing system
        #[arg(long)]
        list_id: Option<String>,
        /// Team ID in the ticketing system
        #[arg(long)]
        team_id: Option<String>,
        /// Workspace ID in the ticketing system
        #[arg(long)]
        external_workspace_id: Option<String>,
        /// Organization in the ticketing system
        #[arg(long)]
        organization: Option<String>,
    },
    /// List the lists a connection offers, every page
    Lists {
        /// Ticketing connection ID
        connection_id: u64,
        /// Only lists whose name matches
        #[arg(long)]
        search: Option<String>,
        /// Directory (folder or space) ID to list within
        #[arg(long)]
        directory_id: Option<String>,
        /// Kind of directory `--directory-id` names
        #[arg(long, value_enum)]
        directory_type: Option<TicketingListDirectoryType>,
    },
    /// List the projects a connection offers, every page
    Projects {
        /// Ticketing connection ID
        connection_id: u64,
        /// Only projects whose name matches
        #[arg(long)]
        search: Option<String>,
        /// Workspace ID in the ticketing system
        #[arg(long)]
        external_workspace_id: Option<String>,
    },
    /// List the teams a connection offers, every page
    Teams {
        /// Ticketing connection ID
        connection_id: u64,
        /// Only teams whose name matches
        #[arg(long)]
        search: Option<String>,
    },
}
