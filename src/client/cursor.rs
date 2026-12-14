//! Drata v2 cursor pagination: `{ "data": [...], "pagination": { "cursor": <string|null> } }`.
//!
//! The loop sends `?size=<n>&cursor=<c>`, hands each item to a sink, and stops
//! at a null cursor. `size` is the op's spec `size` maximum, passed by the
//! caller (`audit request controls` allows 50, the rest 500).
//!
//! Fail closed: every page must be an object with an array `data` and a
//! `pagination` object whose `cursor` is a non-empty string or null. Anything
//! else is an error naming the path and page number. Missing `pagination`,
//! a missing `cursor`, or an empty cursor used to read as "last page" and
//! truncate the list silently. A page is checked whole before any of its
//! items reaches the sink, so a buffered list prints nothing on a bad page.
//!
//! Hardened: a repeated cursor (no forward progress) aborts, and `MAX_PAGES`
//! caps total requests. Paced: page requests are spaced `page_interval` apart,
//! so a large tenant (~495k assets, ~945k events) cannot outrun Drata's
//! 500/min limit and trip the edge's multi-minute 429 block.

use super::{DrataClient, MAX_PAGES, encode_query};
use eyre::{Context, Result, bail};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::io::Write;
use tokio::time::sleep;
use tracing::{debug, instrument, trace};

/// The spec's `size` maximum on every curated cursor list except
/// `audit request controls` (50). Callers pass their op's maximum to the drain.
pub const CURSOR_SIZE_MAX: u32 = 500;

/// What one drain saw: item and page counts, and the first page's top-level
/// keys other than `data` and `pagination` (`lastCheck` on monitor
/// failures | passes).
#[derive(Debug, Default)]
pub(crate) struct Drain {
    pub items: u64,
    pub pages: u32,
    pub envelope: Map<String, Value>,
}

/// Check one page's shape and read its items and next cursor (`None` on the
/// last page). Pure.
pub(crate) fn read_page<'a>(path: &str, page: u32, body: &'a Value) -> Result<(&'a [Value], Option<String>)> {
    let Some(obj) = body.as_object() else {
        bail!("cursor pagination on {path}, page {page}: the page is not a JSON object");
    };
    let Some(items) = obj.get("data").and_then(Value::as_array) else {
        bail!("cursor pagination on {path}, page {page}: the page has no array `data`");
    };
    let Some(pagination) = obj.get("pagination").and_then(Value::as_object) else {
        bail!("cursor pagination on {path}, page {page}: the page has no `pagination` object");
    };
    let next = match pagination.get("cursor") {
        Some(Value::Null) => None,
        Some(Value::String(c)) if !c.is_empty() => Some(c.clone()),
        Some(other) => {
            bail!(
                "cursor pagination on {path}, page {page}: `pagination.cursor` must be a non-empty string or null, got {other}"
            )
        }
        None => bail!("cursor pagination on {path}, page {page}: `pagination` has no `cursor`"),
    };
    Ok((items.as_slice(), next))
}

/// `path` with `size` and, after the first page, `cursor` appended. Pure.
fn page_url(path: &str, size: u32, cursor: Option<&str>) -> String {
    let sep = if path.contains('?') { '&' } else { '?' };
    match cursor {
        Some(c) => format!("{path}{sep}size={size}&cursor={}", encode_query(c)),
        None => format!("{path}{sep}size={size}"),
    }
}

impl DrataClient {
    /// Every item of a cursor-paginated list, `max_size` per page (the op's
    /// spec `size` maximum). `path` may already carry query parameters.
    #[instrument(skip(self))]
    pub async fn get_all(&self, path: &str, max_size: u32) -> Result<Vec<Value>> {
        self.get_all_limited(path, max_size, None).await
    }

    /// `get_all`, stopping once `limit` items are collected.
    #[instrument(skip(self))]
    pub async fn get_all_limited(&self, path: &str, max_size: u32, limit: Option<usize>) -> Result<Vec<Value>> {
        let mut all = Vec::new();
        let drain = self
            .drain_pages(path, max_size, limit, |item| {
                all.push(item.clone());
                Ok(())
            })
            .await?;
        debug!(total = drain.items, pages = drain.pages, "cursor pagination complete");
        Ok(all)
    }

    /// `get_all`, plus the first page's top-level keys other than `data` and
    /// `pagination` (e.g. `lastCheck`), which `get_all` drops.
    #[instrument(skip(self))]
    pub async fn get_all_envelope(&self, path: &str, max_size: u32) -> Result<(Vec<Value>, Map<String, Value>)> {
        let mut all = Vec::new();
        let drain = self
            .drain_pages(path, max_size, None, |item| {
                all.push(item.clone());
                Ok(())
            })
            .await?;
        debug!(
            total = drain.items,
            pages = drain.pages,
            keys = drain.envelope.len(),
            "cursor envelope drain complete"
        );
        Ok((all, drain.envelope))
    }

    /// Stream every item as NDJSON: one JSON object per line to `writer`
    /// instead of buffering. The `--all` path for large tenants.
    #[instrument(skip(self, writer))]
    pub async fn stream_all<W: Write>(&self, path: &str, max_size: u32, writer: &mut W) -> Result<u64> {
        self.stream_all_limited(path, max_size, None, writer).await
    }

    /// `stream_all`, stopping once `limit` items are written.
    #[instrument(skip(self, writer))]
    pub async fn stream_all_limited<W: Write>(
        &self,
        path: &str,
        max_size: u32,
        limit: Option<usize>,
        writer: &mut W,
    ) -> Result<u64> {
        let drain = self
            .drain_pages(path, max_size, limit, |item| {
                let line = serde_json::to_string(item).context("Failed to serialize item as NDJSON")?;
                writeln!(writer, "{}", line).context("Failed to write NDJSON line")?;
                Ok(())
            })
            .await?;
        debug!(total_items = drain.items, pages = drain.pages, "stream_all complete");
        Ok(drain.items)
    }

    /// The one cursor loop behind `get_all*` and `stream_all*`. Requests
    /// `max_size` per page (or `limit`, when smaller), checks each page whole
    /// (`read_page`), hands its items to `sink`, and stops at a null cursor or
    /// at `limit` items.
    pub(crate) async fn drain_pages<F>(
        &self,
        path: &str,
        max_size: u32,
        limit: Option<usize>,
        mut sink: F,
    ) -> Result<Drain>
    where
        F: FnMut(&Value) -> Result<()>,
    {
        let mut cursor: Option<String> = None;
        let mut seen: HashSet<String> = HashSet::new();
        let size = match limit {
            Some(n) => n.clamp(1, max_size as usize) as u32,
            None => max_size,
        };
        let mut drain = Drain::default();
        let mut last_page: Option<tokio::time::Instant> = None;

        loop {
            if limit.is_some_and(|n| drain.items >= n as u64) {
                break;
            }
            drain.pages += 1;
            let page = drain.pages;
            if page > MAX_PAGES {
                bail!(
                    "cursor pagination hit the {MAX_PAGES}-page cap on {path} after {} items (size {size}) \
                     without a null cursor; the result set is larger than the cap allows",
                    drain.items
                );
            }

            if let Some(prev) = last_page {
                let wait = self.page_interval.saturating_sub(prev.elapsed());
                if !wait.is_zero() {
                    trace!(wait_ms = wait.as_millis() as u64, "pacing page request");
                    sleep(wait).await;
                }
            }
            last_page = Some(tokio::time::Instant::now());

            let body = self.get(&page_url(path, size, cursor.as_deref())).await?;
            let (items, next) = read_page(path, page, &body)?;
            if page == 1
                && let Some(obj) = body.as_object()
            {
                drain.envelope = obj
                    .iter()
                    .filter(|(k, _)| *k != "data" && *k != "pagination")
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
            }
            trace!(page, items = items.len(), "draining page");
            for item in items {
                if limit.is_some_and(|n| drain.items >= n as u64) {
                    break;
                }
                sink(item)?;
                drain.items += 1;
            }

            match next {
                Some(n) => {
                    // No-progress guard: a server that echoes the same cursor
                    // forever would otherwise loop until MAX_PAGES.
                    if !seen.insert(n.clone()) {
                        bail!(
                            "repeated cursor {n:?} detected on path {path}, page {page}; \
                             server is not making forward progress. Aborting to avoid \
                             returning silently truncated results."
                        );
                    }
                    cursor = Some(n);
                }
                None => break,
            }
        }

        Ok(drain)
    }
}

#[cfg(test)]
mod tests;
