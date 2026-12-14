//! Shared `search` verb behavior for the `*-search` ops (`risk search`,
//! `vendor search` and `personnel search`) and their custom-field filters.
//!
//! Default: fetch every page and print rows like a list. With facets: fetch a
//! single page with `facets[]` set and print the whole `{data, pagination,
//! facets}` envelope. The envelope is always printed as JSON because the table
//! renderer shows only `data[]` and would drop the facet counts.

use crate::UsageError;
use crate::cli::ListArgs;
use crate::cli::OutputFormat;
use crate::client::{CURSOR_SIZE_MAX, DrataClient};
use crate::config::Config;
use crate::output::print_value;
use crate::query::QueryPath;
use crate::resources::list::{print_count, print_items};
use clap::ValueEnum;
use eyre::{Result, bail};
use serde_json::{Value, json};
use tracing::{debug, instrument};

/// Append `facets[]=<name>` once per facet. Pure.
pub fn facet_path(mut query: QueryPath, facets: &[String]) -> String {
    query.push_each("facets[]", facets);
    query.finish()
}

/// Append the indexed custom-field filters the `*-search` ops share:
/// `<id|name>=<value>` as `customFields[i][customFieldId|name]` and
/// `customFields[i][value]`; `<id|name>=<gte>..<lte>` as
/// `customRangeFields[i][...]` with either bound (one is required). Pure.
pub fn push_custom_fields(q: &mut QueryPath, equal: &[String], range: &[String]) -> Result<()> {
    for (i, filter) in equal.iter().enumerate() {
        let (field, value) = split_filter("--custom-field", filter)?;
        q.push(&format!("customFields[{i}][{}]", field_key(field)), field)
            .push(&format!("customFields[{i}][value]"), value);
    }
    for (i, filter) in range.iter().enumerate() {
        let (field, bounds) = split_filter("--custom-range-field", filter)?;
        let (gte, lte) = bounds
            .split_once("..")
            .ok_or_else(|| eyre::eyre!("--custom-range-field `{filter}`: expected <id|name>=<gte>..<lte>"))?;
        if gte.is_empty() && lte.is_empty() {
            bail!("--custom-range-field `{filter}`: give at least one of gte or lte");
        }
        q.push(&format!("customRangeFields[{i}][{}]", field_key(field)), field);
        if !gte.is_empty() {
            q.push(&format!("customRangeFields[{i}][gte]"), gte);
        }
        if !lte.is_empty() {
            q.push(&format!("customRangeFields[{i}][lte]"), lte);
        }
    }
    Ok(())
}

/// `<id|name>=<rest>` split at the first `=`. Pure.
fn split_filter<'a>(flag: &str, filter: &'a str) -> Result<(&'a str, &'a str)> {
    match filter.split_once('=') {
        Some((field, rest)) if !field.is_empty() => Ok((field, rest)),
        _ => bail!("{flag} `{filter}`: expected <id|name>=<value>"),
    }
}

/// A numeric field reference is a `customFieldId`, anything else a `name`.
fn field_key(field: &str) -> &'static str {
    if field.parse::<u64>().is_ok() { "customFieldId" } else { "name" }
}

/// Fetch a search over `query`. Every page as `{data: rows}` when `facets` is
/// empty; one page and the whole `{data, pagination, facets}` envelope when it
/// is not.
#[instrument(skip(client, query))]
pub async fn fetch(client: &DrataClient, query: QueryPath, facets: &[String]) -> Result<Value> {
    if facets.is_empty() {
        let items = client.get_all(&query.finish(), CURSOR_SIZE_MAX).await?;
        debug!(rows = items.len(), "search: all pages");
        Ok(json!({ "data": items }))
    } else {
        debug!(?facets, "search: single page with facets");
        client.get(&facet_path(query, facets)).await
    }
}

/// Run a search and print it: rows in the configured format, streamed as
/// NDJSON with `--all`, or (with facets) the whole envelope as JSON.
/// `--count` prints only the total. `--all` with facets is a usage error (exit
/// 2, nothing sent): facets come from one page's envelope, NDJSON has rows only.
#[instrument(skip(client, config, query, list))]
pub async fn run<S: ValueEnum + Clone + Send + Sync + 'static>(
    client: &DrataClient,
    config: &Config,
    query: QueryPath,
    facets: &[String],
    list: &ListArgs<S>,
) -> Result<()> {
    if list.count {
        return print_count(client, config, &query.finish()).await;
    }
    if list.all {
        if !facets.is_empty() {
            return Err(eyre::Report::new(UsageError(
                "--all streams rows as NDJSON; facets come from one page's envelope, so drop --all or the facets"
                    .to_string(),
            )));
        }
        return print_items(client, config, &query.finish(), true).await;
    }
    let value = fetch(client, query, facets).await?;
    let format = if facets.is_empty() { &config.output_format } else { &OutputFormat::Json };
    print_value(&value, format);
    Ok(())
}

#[cfg(test)]
mod tests;
