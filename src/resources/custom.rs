//! `drata custom-field ...` and `drata custom-connection ...`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `custom-field list` | GET | `/custom-field-definitions` |
//! | `custom-field get` | GET | `/custom-field-definitions/{customFieldId}` (id or `name:<name>`) |
//! | `custom-field create` | POST | `/custom-field-definitions` |
//! | `custom-connection resource-attribute` | GET | `/workspaces/{w}/custom-connections/{c}/resources/{r}/attributes` |

pub mod connection;
pub mod field;

use crate::cli::{CustomConnectionAction, CustomFieldAction};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::output::print_value;
use crate::resources::list::print_sorted;
use crate::spec;
use eyre::{Result, bail};
use tracing::{debug, instrument};

pub fn example_if_requested(action: &CustomFieldAction) -> Option<Result<String>> {
    match action {
        CustomFieldAction::Create { example: true, .. } => Some(
            spec::example_for_operation(crate::backend::Backend::Drata, "POST", "/custom-field-definitions").and_then(
                |s| s.ok_or_else(|| eyre::eyre!("operation `POST /custom-field-definitions` has no JSON request body")),
            ),
        ),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle_field(
    action: &CustomFieldAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        CustomFieldAction::List {
            entity_type,
            hidden,
            order,
        } => {
            let path = field::list_path(entity_type.as_ref(), *hidden);
            debug!(path, "custom-field list");
            print_sorted(client, config, &path, order).await?;
        }
        CustomFieldAction::Get { custom_field_id } => {
            let path = field::get_path(custom_field_id)?;
            debug!(path, "custom-field get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        CustomFieldAction::Create {
            name,
            description,
            clear_description,
            field_type,
            hidden,
            required,
            option,
            data,
            example: _,
        } => {
            client.require_writes("POST", field::COLLECTION)?;
            let flags = field::CreateFlags {
                name: name.as_deref(),
                description: description.as_deref(),
                clear_description: *clear_description,
                field_type: field_type.as_ref(),
                hidden: *hidden,
                required: *required,
                options: option,
            };
            let body = field::build_create_body(&flags, data.as_deref())?;
            debug!("custom-field create");
            if !confirm("POST", field::COLLECTION)? {
                bail!("aborted");
            }
            print_value(&client.post(field::COLLECTION, body).await?, &config.output_format);
        }
    }
    Ok(())
}

#[instrument(skip_all)]
pub async fn handle_connection(action: &CustomConnectionAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        CustomConnectionAction::ResourceAttribute {
            workspace_id,
            connection_id,
            resource_id,
        } => {
            let path = connection::attributes_path(workspace_id, connection_id, resource_id)?;
            debug!(path, "custom-connection resource-attribute");
            print_value(&client.get(&path).await?, &config.output_format);
            Ok(())
        }
    }
}
