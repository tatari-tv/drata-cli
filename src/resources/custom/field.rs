//! Custom field definition bodies and paths. Pure but for reading `--data`.

use crate::cli::{CustomFieldEntityType, CustomFieldType};
use crate::data::{self, DataSource, Flags};
use crate::path;
use crate::query::{QueryPath, wire_name};
use eyre::{Result, bail};
use serde_json::{Value, json};

pub const COLLECTION: &str = "/custom-field-definitions";

/// The spec's `maxLength` on `name`.
const MAX_NAME: usize = 191;
/// The spec's `maxLength` on `description`.
const MAX_DESCRIPTION: usize = 30000;
/// The spec's `minItems` / `maxItems` on `options`.
const OPTIONS: std::ops::RangeInclusive<usize> = 2..=100;

/// `GET /custom-field-definitions` with the `entityType` and `isHidden` filters.
pub fn list_path(entity_type: Option<&CustomFieldEntityType>, hidden: Option<bool>) -> String {
    let mut q = QueryPath::new(COLLECTION);
    q.push_opt("entityType", entity_type.map(wire_name))
        .push_opt("isHidden", hidden);
    q.finish()
}

/// `GET /custom-field-definitions/{customFieldId}`, the id one encoded
/// segment (`name:Regulatory Owner` holds a space).
pub fn get_path(custom_field_id: &str) -> Result<String> {
    path::build("/custom-field-definitions/{customFieldId}", &[&custom_field_id])
}

/// The create flags the user gave.
#[derive(Debug, Default)]
pub struct CreateFlags<'a> {
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub clear_description: bool,
    pub field_type: Option<&'a CustomFieldType>,
    pub hidden: bool,
    pub required: bool,
    pub options: &'a [String],
}

/// `POST /custom-field-definitions` body: `--data` merged with the given
/// flags. `name`, `fieldType`, `isHidden` and `isRequired` are required by
/// the spec; the two booleans default to `false` when neither a switch nor
/// `--data` sets them. `--option` builds the OPTIONS list in the order given
/// (positions from 1, none hidden); the spec requires 2 to 100 options for an
/// OPTIONS field and defines none for any other type.
pub fn build_create_body(flags: &CreateFlags<'_>, data: Option<&str>) -> Result<Value> {
    let mut given = Flags::new();
    given
        .set_opt("name", flags.name)
        .set_opt("description", flags.description)
        .set_if("description", flags.clear_description, Value::Null)
        .set_opt("fieldType", flags.field_type.map(wire_name))
        .set_if("isHidden", flags.hidden, true)
        .set_if("isRequired", flags.required, true);
    if !flags.options.is_empty() {
        if !OPTIONS.contains(&flags.options.len()) {
            bail!(
                "--option takes {} to {} values for an OPTIONS field, got {}",
                OPTIONS.start(),
                OPTIONS.end(),
                flags.options.len()
            );
        }
        let options: Vec<Value> = flags
            .options
            .iter()
            .enumerate()
            .map(|(i, value)| json!({ "value": value, "position": i + 1, "isHidden": false }))
            .collect();
        given.set("options", options);
    }
    let mut body = data::merge(data, DataSource::Any, given)?;
    data::require(&body, "name", "--name")?;
    data::require(&body, "fieldType", "--field-type")?;
    if body["name"].as_str().is_some_and(|n| n.chars().count() > MAX_NAME) {
        bail!("--name takes at most {MAX_NAME} characters");
    }
    if body["description"]
        .as_str()
        .is_some_and(|d| d.chars().count() > MAX_DESCRIPTION)
    {
        bail!("--description takes at most {MAX_DESCRIPTION} characters");
    }
    let is_options = body["fieldType"] == wire_name(&CustomFieldType::Options).as_str();
    let has_options = body.get("options").is_some_and(|o| !o.is_null());
    match (is_options, has_options) {
        (true, false) => bail!(
            "an OPTIONS field requires --option with {} to {} values",
            OPTIONS.start(),
            OPTIONS.end()
        ),
        (false, true) if !flags.options.is_empty() => {
            bail!("--option is only for an OPTIONS field (numeric options and currency go through --data)")
        }
        _ => {}
    }
    for (field_type, key) in [
        (CustomFieldType::Currency, "currency"),
        (CustomFieldType::OptionsNumeric, "numericOptions"),
    ] {
        let name = wire_name(&field_type);
        if body["fieldType"] == name.as_str() && body.get(key).is_none_or(Value::is_null) {
            bail!("a {name} field requires `{key}` in --data (the spec requires it when fieldType is {name})");
        }
    }
    if let Some(object) = body.as_object_mut() {
        object.entry("isHidden").or_insert(Value::Bool(false));
        object.entry("isRequired").or_insert(Value::Bool(false));
    }
    Ok(body)
}

#[cfg(test)]
mod tests;
