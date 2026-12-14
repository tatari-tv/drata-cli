//! The shared `--data` reader for `raw` and every curated `--data` flag.
//!
//! A `--data` value is one of:
//! - `@path`: read the JSON body from the file at `path`,
//! - `-`: read the JSON body from stdin,
//! - anything else: inline JSON.
//!
//! `DataSource::FileOrStdinOnly` rejects the inline form before reading
//! anything, for bodies that carry secrets (cloud credentials): inline JSON
//! would land in shell history and the process table.
//!
//! A curated command builds its body with `merge`: start from `--data`, then
//! each flag given on the command line overwrites its key. Callers pass only
//! flags the user gave (an `Option` that is `Some`, a switch that is set), so a
//! clap default never overwrites `--data`, and an explicit `null` in `--data`
//! survives. Validation, the preamble and the confirm all read the merged body.

use eyre::{Context, Result, bail};
use serde_json::{Map, Value};
use std::io::Read;
use tracing::debug;

/// Which `--data` forms a command accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataSource {
    /// Inline JSON, `@file` or `-`.
    Any,
    /// `@file` or `-` only; inline JSON is an error.
    FileOrStdinOnly,
}

/// Resolve a `--data` argument into a JSON value, honoring `source`.
pub fn read_data(data: &str, source: DataSource) -> Result<Value> {
    let raw = if data == "-" {
        debug!("reading --data from stdin");
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .context("Failed to read JSON from stdin")?;
        buf
    } else if let Some(file) = data.strip_prefix('@') {
        debug!(file, "reading --data from file");
        std::fs::read_to_string(file).with_context(|| format!("Failed to read --data file `{}`", file))?
    } else {
        if source == DataSource::FileOrStdinOnly {
            bail!(
                "--data here accepts only @file or - (stdin): the body carries credentials, \
                 and inline JSON would leave them in shell history"
            );
        }
        // Inline JSON. Length only, never the body.
        debug!(bytes = data.len(), "parsing inline --data JSON");
        data.to_string()
    };

    serde_json::from_str(&raw).context("--data is not valid JSON")
}

/// The flags a user gave, as body keys, in the order they are added. Only a
/// given flag goes in: `set_opt` skips `None`, `set_if` skips `false`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Flags(Map<String, Value>);

impl Flags {
    pub fn new() -> Self {
        Self::default()
    }

    /// `key: value`, unconditionally.
    pub fn set(&mut self, key: &str, value: impl Into<Value>) -> &mut Self {
        self.0.insert(key.to_string(), value.into());
        self
    }

    /// `key: value` when the flag was given.
    pub fn set_opt<T: Into<Value>>(&mut self, key: &str, value: Option<T>) -> &mut Self {
        if let Some(v) = value {
            self.set(key, v);
        }
        self
    }

    /// `key: value` when the switch was set.
    pub fn set_if(&mut self, key: &str, on: bool, value: impl Into<Value>) -> &mut Self {
        if on {
            self.set(key, value);
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A flag-built body object as given flags: every key it holds was given.
impl From<Map<String, Value>> for Flags {
    fn from(map: Map<String, Value>) -> Self {
        Self(map)
    }
}

/// The request body: `--data` (an object; none means `{}`), then every given
/// flag overwriting its key. A non-object `--data` is taken whole only when no
/// flag was given; with a flag there is nothing to merge it into.
pub fn merge(data: Option<&str>, source: DataSource, flags: Flags) -> Result<Value> {
    let base = data.map(|d| read_data(d, source)).transpose()?;
    merge_value(base, flags)
}

/// `merge` over an already-read `--data` value. Pure.
pub fn merge_value(base: Option<Value>, flags: Flags) -> Result<Value> {
    match base {
        None => Ok(Value::Object(flags.0)),
        Some(Value::Object(mut body)) => {
            debug!(
                data_keys = body.len(),
                flag_keys = flags.0.len(),
                "merging --data with flags"
            );
            body.extend(flags.0);
            Ok(Value::Object(body))
        }
        Some(other) if flags.is_empty() => Ok(other),
        Some(_) => bail!("--data is not a JSON object, so the flags given with it have nothing to merge into"),
    }
}

/// `Err` naming `flag` when the merged body lacks `key` or holds `null` there.
pub fn require(body: &Value, key: &str, flag: &str) -> Result<()> {
    match body.get(key) {
        Some(v) if !v.is_null() => Ok(()),
        _ => bail!("requires {flag} (or `{key}` in --data)"),
    }
}

/// `Err` when the merged body is an empty object: an update with nothing to
/// change. `what` names the flags that would give it a field.
pub fn require_any(body: &Value, what: &str) -> Result<()> {
    if body.as_object().is_some_and(Map::is_empty) {
        bail!("nothing to send: give {what}, or --data");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
