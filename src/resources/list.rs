//! The shared halves of every cursor list: `--sort`/`--sort-dir` onto the
//! query, `--all` (NDJSON), and `--count`, one request that prints the total.

use crate::cli::{ListArgs, SortArgs, UncountedListArgs};
use crate::client::{CURSOR_SIZE_MAX, DrataClient};
use crate::config::Config;
use crate::output::print_value;
use crate::query::{QueryPath, wire_name};
use clap::ValueEnum;
use eyre::{Result, eyre};
use serde_json::{Value, json};
use tracing::{debug, instrument};

/// Append `sort` and `sortDir` when given.
pub fn push_order<S: ValueEnum + Clone + Send + Sync + 'static>(q: &mut QueryPath, order: &SortArgs<S>) {
    q.push_opt("sort", order.sort.as_ref().map(wire_name));
    q.push_opt("sortDir", order.sort_dir.as_ref().map(wire_name));
}

/// `path` (which may carry filters) with `sort` and `sortDir` appended. Pure.
pub fn ordered<S: ValueEnum + Clone + Send + Sync + 'static>(path: impl Into<String>, order: &SortArgs<S>) -> String {
    let mut q = QueryPath::new(path);
    push_order(&mut q, order);
    q.finish()
}

/// `path` with the list's sort flags appended. Pure.
pub fn listed<S: ValueEnum + Clone + Send + Sync + 'static>(path: impl Into<String>, list: &ListArgs<S>) -> String {
    ordered(path, &list.order)
}

/// The `--count` request: `path` plus `size=1&includeTotalCount=true`. Pure.
pub fn count_path(path: &str) -> String {
    let mut q = QueryPath::new(path);
    q.push("size", 1).push("includeTotalCount", true);
    q.finish()
}

/// `{"totalCount": N}` from a first page. A page with no numeric
/// `pagination.totalCount` is an error: the server ignored the request, and a
/// missing total must not print as zero. Pure.
pub fn total_of(path: &str, page: &Value) -> Result<Value> {
    page.pointer("/pagination/totalCount")
        .filter(|n| n.is_number())
        .map(|n| json!({ "totalCount": n }))
        .ok_or_else(|| eyre!("--count on {path}: the response has no numeric `pagination.totalCount`"))
}

/// One request for the total of `path`; prints `{"totalCount": N}`.
#[instrument(skip(client, config))]
pub async fn print_count(client: &DrataClient, config: &Config, path: &str) -> Result<()> {
    let page = client.get(&count_path(path)).await?;
    let total = total_of(path, &page)?;
    debug!(%total, "counted list");
    print_value(&total, &config.output_format);
    Ok(())
}

/// How a list prints its items: buffered as `{"data": [...]}`, or (`--all`)
/// streamed as NDJSON; `limit` (`--limit`) stops after that many items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Output {
    all: bool,
    limit: Option<usize>,
}

/// Drain `path` in pages of `page_size` (the op's spec `size` maximum) and
/// print it the way `output` says.
async fn drain(client: &DrataClient, config: &Config, path: &str, output: Output, page_size: u32) -> Result<()> {
    if output.all {
        let mut stdout = std::io::stdout();
        let written = client
            .stream_all_limited(path, page_size, output.limit, &mut stdout)
            .await?;
        debug!(written, "list streamed");
    } else {
        let items = client.get_all_limited(path, page_size, output.limit).await?;
        debug!(items = items.len(), "list buffered");
        print_value(&json!({ "data": items }), &config.output_format);
    }
    Ok(())
}

/// A list: `--count` prints the total, otherwise every item, streamed as
/// NDJSON with `--all`. `path` may carry filters; the sort flags are appended.
pub async fn print_list<S: ValueEnum + Clone + Send + Sync + 'static>(
    client: &DrataClient,
    config: &Config,
    path: &str,
    list: &ListArgs<S>,
) -> Result<()> {
    print_list_limited(client, config, path, list, None).await
}

/// `print_list` that stops once `limit` (`--limit`) items are in hand.
#[instrument(skip(client, config, list))]
pub async fn print_list_limited<S: ValueEnum + Clone + Send + Sync + 'static>(
    client: &DrataClient,
    config: &Config,
    path: &str,
    list: &ListArgs<S>,
    limit: Option<usize>,
) -> Result<()> {
    let path = listed(path, list);
    if list.count {
        return print_count(client, config, &path).await;
    }
    let output = Output { all: list.all, limit };
    drain(client, config, &path, output, CURSOR_SIZE_MAX).await
}

/// Every item of `path` (which already carries its filters and sort), as
/// `{"data": [...]}`, or streamed as NDJSON when `all`.
pub async fn print_items(client: &DrataClient, config: &Config, path: &str, all: bool) -> Result<()> {
    drain(client, config, path, Output { all, limit: None }, CURSOR_SIZE_MAX).await
}

/// `print_list` for a list whose op has no `includeTotalCount`.
pub async fn print_uncounted_list<S: ValueEnum + Clone + Send + Sync + 'static>(
    client: &DrataClient,
    config: &Config,
    path: &str,
    list: &UncountedListArgs<S>,
) -> Result<()> {
    print_uncounted_paged(client, config, path, list, CURSOR_SIZE_MAX).await
}

/// `print_uncounted_list` for an op whose spec `size` maximum is not
/// `CURSOR_SIZE_MAX`: pages of `page_size` items.
#[instrument(skip(client, config, list))]
pub async fn print_uncounted_paged<S: ValueEnum + Clone + Send + Sync + 'static>(
    client: &DrataClient,
    config: &Config,
    path: &str,
    list: &UncountedListArgs<S>,
    page_size: u32,
) -> Result<()> {
    let output = Output {
        all: list.all,
        limit: None,
    };
    drain(client, config, &ordered(path, &list.order), output, page_size).await
}

#[cfg(test)]
mod tests;
