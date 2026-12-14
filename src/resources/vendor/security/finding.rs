//! Security-review notes and observations (both beta).
//!
//! The two collections are one shape: a free-text field (`note` or
//! `observation`), an optional `source`, and an optional related assessment.
//! One implementation, parameterized by `Kind`:
//!
//! | Verb | Method | Path |
//! |------|--------|------|
//! | `list` | GET | `/vendors/{v}/security-reviews/{r}/<notes\|observations>` |
//! | `get` | GET | `.../<collection>/{id}` |
//! | `create` | POST | `.../<collection>` |
//! | `update` | PUT | `.../<collection>/{id}` |
//! | `remove` | DELETE | `.../<collection>/{id}` |

use crate::cli::{FindingExpand, ListArgs, SecurityReviewNoteAction, SecurityReviewObservationAction};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::expand::append_expand;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

/// Which of the two collections a verb addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Note,
    Observation,
}

impl Kind {
    /// The path segment after the security review.
    fn segment(self) -> &'static str {
        match self {
            Kind::Note => "notes",
            Kind::Observation => "observations",
        }
    }

    /// The body field holding the free text.
    fn field(self) -> &'static str {
        match self {
            Kind::Note => "note",
            Kind::Observation => "observation",
        }
    }

    /// The spec path template of the create op, for `--example`.
    fn create_spec_path(self) -> &'static str {
        match self {
            Kind::Note => "/vendors/{vendorId}/security-reviews/{securityReviewId}/notes",
            Kind::Observation => "/vendors/{vendorId}/security-reviews/{securityReviewId}/observations",
        }
    }

    /// The spec path template of one item (get, update, remove).
    fn item_template(self) -> &'static str {
        self.update_spec_path()
    }

    /// The spec path template of the update op, for `--example`.
    fn update_spec_path(self) -> &'static str {
        match self {
            Kind::Note => "/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}",
            Kind::Observation => "/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}",
        }
    }
}

/// One verb with the review's collection path already built.
#[derive(Debug)]
pub struct Target<'a> {
    pub kind: Kind,
    pub vendor_id: &'a str,
    pub security_review_id: u64,
    pub collection: String,
    pub op: Op<'a>,
}

impl Target<'_> {
    /// `<collection>/{id}` through `path::build`.
    pub fn item_path(&self, id: u64) -> Result<String> {
        item_path(self.kind, self.vendor_id, self.security_review_id, id)
    }
}

#[derive(Debug)]
pub enum Op<'a> {
    List {
        assessment_id: Option<u64>,
        expand: Vec<String>,
        list: &'a ListArgs,
    },
    Get {
        id: u64,
        expand: Vec<String>,
    },
    Create {
        text: Option<&'a str>,
        source: Option<&'a str>,
        assessment_id: Option<u64>,
        data: Option<&'a str>,
    },
    Update {
        id: u64,
        text: Option<&'a str>,
        source: Option<&'a str>,
        clear_source: bool,
        data: Option<&'a str>,
    },
    Remove {
        id: u64,
    },
}

impl Op<'_> {
    /// The verb name, for logs: a `Create`/`Update` carries the body text, so
    /// the op itself is never a log field.
    pub fn verb(&self) -> &'static str {
        match self {
            Op::List { .. } => "list",
            Op::Get { .. } => "get",
            Op::Create { .. } => "create",
            Op::Update { .. } => "update",
            Op::Remove { .. } => "remove",
        }
    }
}

/// `<collection>` path of a review's notes or observations. Pure.
pub fn collection_path(vendor_id: &str, security_review_id: u64, kind: Kind) -> Result<String> {
    let template = [
        "/vendors/{vendorId}/security-reviews/{securityReviewId}/",
        kind.segment(),
    ]
    .concat();
    path::build(&template, &[&vendor_id, &security_review_id])
}

fn wire_names(expand: &[FindingExpand]) -> Vec<String> {
    expand.iter().map(wire_name).collect()
}

const MISSING_IDS: &str =
    "requires <vendor_id> <security_review_id> (and the item id for update); use --example to print the body skeleton";

/// Fold a clap note action into a `Target`. `create`/`update` ids are optional
/// in clap only so `--example` runs without them; here they are required.
pub fn note_target(action: &SecurityReviewNoteAction) -> Result<Target<'_>> {
    let kind = Kind::Note;
    Ok(match action {
        SecurityReviewNoteAction::List {
            vendor_id,
            security_review_id,
            assessment_id,
            expand,
            list,
        } => Target {
            kind,
            vendor_id,
            security_review_id: *security_review_id,
            collection: collection_path(vendor_id, *security_review_id, kind)?,
            op: Op::List {
                assessment_id: *assessment_id,
                expand: wire_names(expand),
                list,
            },
        },
        SecurityReviewNoteAction::Get {
            vendor_id,
            security_review_id,
            note_id,
            expand,
        } => Target {
            kind,
            vendor_id,
            security_review_id: *security_review_id,
            collection: collection_path(vendor_id, *security_review_id, kind)?,
            op: Op::Get {
                id: *note_id,
                expand: wire_names(expand),
            },
        },
        SecurityReviewNoteAction::Create {
            vendor_id,
            security_review_id,
            note,
            source,
            assessment_id,
            data,
            example: _,
        } => {
            let (Some(vendor_id), Some(security_review_id)) = (vendor_id, security_review_id) else {
                bail!("`vendor security-review note create` {MISSING_IDS}");
            };
            Target {
                kind,
                vendor_id,
                security_review_id: *security_review_id,
                collection: collection_path(vendor_id, *security_review_id, kind)?,
                op: Op::Create {
                    text: note.as_deref(),
                    source: source.as_deref(),
                    assessment_id: *assessment_id,
                    data: data.as_deref(),
                },
            }
        }
        SecurityReviewNoteAction::Update {
            vendor_id,
            security_review_id,
            note_id,
            note,
            source,
            clear_source,
            data,
            example: _,
        } => {
            let (Some(vendor_id), Some(security_review_id), Some(note_id)) = (vendor_id, security_review_id, note_id)
            else {
                bail!("`vendor security-review note update` {MISSING_IDS}");
            };
            Target {
                kind,
                vendor_id,
                security_review_id: *security_review_id,
                collection: collection_path(vendor_id, *security_review_id, kind)?,
                op: Op::Update {
                    id: *note_id,
                    text: note.as_deref(),
                    source: source.as_deref(),
                    clear_source: *clear_source,
                    data: data.as_deref(),
                },
            }
        }
        SecurityReviewNoteAction::Remove {
            vendor_id,
            security_review_id,
            note_id,
        } => Target {
            kind,
            vendor_id,
            security_review_id: *security_review_id,
            collection: collection_path(vendor_id, *security_review_id, kind)?,
            op: Op::Remove { id: *note_id },
        },
    })
}

/// Fold a clap observation action into a `Target`.
pub fn observation_target(action: &SecurityReviewObservationAction) -> Result<Target<'_>> {
    let kind = Kind::Observation;
    Ok(match action {
        SecurityReviewObservationAction::List {
            vendor_id,
            security_review_id,
            assessment_id,
            expand,
            list,
        } => Target {
            kind,
            vendor_id,
            security_review_id: *security_review_id,
            collection: collection_path(vendor_id, *security_review_id, kind)?,
            op: Op::List {
                assessment_id: *assessment_id,
                expand: wire_names(expand),
                list,
            },
        },
        SecurityReviewObservationAction::Get {
            vendor_id,
            security_review_id,
            observation_id,
            expand,
        } => Target {
            kind,
            vendor_id,
            security_review_id: *security_review_id,
            collection: collection_path(vendor_id, *security_review_id, kind)?,
            op: Op::Get {
                id: *observation_id,
                expand: wire_names(expand),
            },
        },
        SecurityReviewObservationAction::Create {
            vendor_id,
            security_review_id,
            observation,
            source,
            assessment_id,
            data,
            example: _,
        } => {
            let (Some(vendor_id), Some(security_review_id)) = (vendor_id, security_review_id) else {
                bail!("`vendor security-review observation create` {MISSING_IDS}");
            };
            Target {
                kind,
                vendor_id,
                security_review_id: *security_review_id,
                collection: collection_path(vendor_id, *security_review_id, kind)?,
                op: Op::Create {
                    text: observation.as_deref(),
                    source: source.as_deref(),
                    assessment_id: *assessment_id,
                    data: data.as_deref(),
                },
            }
        }
        SecurityReviewObservationAction::Update {
            vendor_id,
            security_review_id,
            observation_id,
            observation,
            source,
            clear_source,
            data,
            example: _,
        } => {
            let (Some(vendor_id), Some(security_review_id), Some(observation_id)) =
                (vendor_id, security_review_id, observation_id)
            else {
                bail!("`vendor security-review observation update` {MISSING_IDS}");
            };
            Target {
                kind,
                vendor_id,
                security_review_id: *security_review_id,
                collection: collection_path(vendor_id, *security_review_id, kind)?,
                op: Op::Update {
                    id: *observation_id,
                    text: observation.as_deref(),
                    source: source.as_deref(),
                    clear_source: *clear_source,
                    data: data.as_deref(),
                },
            }
        }
        SecurityReviewObservationAction::Remove {
            vendor_id,
            security_review_id,
            observation_id,
        } => Target {
            kind,
            vendor_id,
            security_review_id: *security_review_id,
            collection: collection_path(vendor_id, *security_review_id, kind)?,
            op: Op::Remove { id: *observation_id },
        },
    })
}

/// The `--example` skeleton when the action is a create/update `--example`.
pub fn example_if_requested(
    note: Option<&SecurityReviewNoteAction>,
    observation: Option<&SecurityReviewObservationAction>,
) -> Option<Result<String>> {
    let (kind, is_update) = match (note, observation) {
        (Some(SecurityReviewNoteAction::Create { example: true, .. }), _) => (Kind::Note, false),
        (Some(SecurityReviewNoteAction::Update { example: true, .. }), _) => (Kind::Note, true),
        (_, Some(SecurityReviewObservationAction::Create { example: true, .. })) => (Kind::Observation, false),
        (_, Some(SecurityReviewObservationAction::Update { example: true, .. })) => (Kind::Observation, true),
        _ => return None,
    };
    let (method, path) = if is_update {
        ("PUT", kind.update_spec_path())
    } else {
        ("POST", kind.create_spec_path())
    };
    Some(
        spec::example_for_operation(crate::backend::Backend::Drata, method, path)
            .and_then(|s| s.ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))),
    )
}

/// `GET <collection>` path with the optional assessment filter and expand. Pure.
pub fn build_list_path(collection: &str, assessment_id: Option<u64>, expand: &[String]) -> String {
    let mut q = QueryPath::new(collection);
    q.push_opt("vendorAssessmentId", assessment_id);
    append_expand(&q.finish(), expand)
}

/// `GET|PUT|DELETE .../<notes|observations>/{id}` path. Pure.
pub fn item_path(kind: Kind, vendor_id: &str, security_review_id: u64, id: u64) -> Result<String> {
    path::build(kind.item_template(), &[&vendor_id, &security_review_id, &id])
}

/// `POST <collection>` body: `--data` merged with the given flags. The free
/// text is required in the merged body.
pub fn build_create_body(
    kind: Kind,
    text: Option<&str>,
    source: Option<&str>,
    assessment_id: Option<u64>,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt(kind.field(), text)
        .set_opt("source", source)
        .set_opt("vendorAssessmentId", assessment_id);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, kind.field(), &format!("--{}", kind.field()))?;
    Ok(body)
}

/// `PUT <collection>/{id}` body: `--data` merged with the given flags.
/// Omitted fields keep their value; `--clear-source` sends `source: null`.
/// An empty update is an error.
pub fn build_update_body(
    kind: Kind,
    text: Option<&str>,
    source: Option<&str>,
    clear_source: bool,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt(kind.field(), text)
        .set_opt("source", source)
        .set_if("source", clear_source, Value::Null);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require_any(&body, &format!("--{}, --source or --clear-source", kind.field()))?;
    Ok(body)
}

/// Run one note or observation verb.
#[instrument(skip_all, fields(kind = ?target.kind, collection = %target.collection))]
pub async fn handle(client: &DrataClient, config: &Config, confirm: &ConfirmFn, target: Target<'_>) -> Result<()> {
    let kind = target.kind;
    let collection = target.collection.clone();
    debug!(?kind, collection, verb = target.op.verb(), "security-review finding");
    match &target.op {
        Op::List {
            assessment_id,
            expand,
            list,
        } => {
            print_list(
                client,
                config,
                &build_list_path(&collection, *assessment_id, expand),
                list,
            )
            .await?;
        }
        Op::Get { id, expand } => {
            let path = append_expand(&target.item_path(*id)?, expand);
            let resp = client.get(&path).await?;
            print_value(&resp, &config.output_format);
        }
        Op::Create {
            text,
            source,
            assessment_id,
            data,
        } => {
            let body = build_create_body(kind, *text, *source, *assessment_id, *data)?;
            client.require_writes("POST", &collection)?;
            if !confirm("POST", &collection)? {
                bail!("aborted");
            }
            let result = client.post(&collection, body).await?;
            print_value(&result, &config.output_format);
        }
        Op::Update {
            id,
            text,
            source,
            clear_source,
            data,
        } => {
            let body = build_update_body(kind, *text, *source, *clear_source, *data)?;
            let path = target.item_path(*id)?;
            client.require_writes("PUT", &path)?;
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            let result = client.put(&path, body).await?;
            print_value(&result, &config.output_format);
        }
        Op::Remove { id } => {
            let path = target.item_path(*id)?;
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &path)? {
                bail!("aborted");
            }
            let result = client.delete(&path, None).await?;
            print_value(&result, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
