//! The second Drata pagination shape: an opaque `nextPage` token.
//!
//! Ticketing-connection option lists (`GET /ticketing-connections/{id}/
//! projects | lists | teams`) answer `{data, nextPage}`
//! (`TicketingOptionsResponsePublicV2Dto`) and take the token back as the
//! `nextPage` query param. The token comes from the connected ticketing
//! system, not Drata, so it is not the `pagination.cursor` that
//! `DrataClient::drain_pages` follows.
//!
//! Fail closed: every page must be an object with an array `data`, and its
//! `nextPage` must be a non-empty string (more pages) or null/absent (last
//! page). Anything else, or a token the server already gave, is an error
//! naming the path and page number. The caller buffers, so a bad page means
//! nothing is printed.

use super::{DrataClient, MAX_PAGES, encode_query};
use eyre::{Result, bail};
use serde_json::Value;
use std::collections::HashSet;
use tokio::time::sleep;
use tracing::{debug, instrument, trace};

/// What one page says about the next: another token, or the end.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NextPage {
    Token(String),
    End,
}

/// Check one page's shape and read its items and continuation. Pure.
pub(crate) fn read_page<'a>(path: &str, page: u32, body: &'a Value) -> Result<(&'a [Value], NextPage)> {
    let Some(obj) = body.as_object() else {
        bail!("nextPage pagination on {path}, page {page}: the page is not a JSON object");
    };
    let Some(items) = obj.get("data").and_then(Value::as_array) else {
        bail!("nextPage pagination on {path}, page {page}: the page has no array `data`");
    };
    let next = match obj.get("nextPage") {
        None | Some(Value::Null) => NextPage::End,
        Some(Value::String(token)) if !token.is_empty() => NextPage::Token(token.clone()),
        Some(other) => bail!(
            "nextPage pagination on {path}, page {page}: `nextPage` must be a non-empty string or null, got {other}"
        ),
    };
    Ok((items.as_slice(), next))
}

/// `path` with `size` and, after the first page, `nextPage` appended. Pure.
fn page_url(path: &str, size: u32, token: Option<&str>) -> String {
    let sep = if path.contains('?') { '&' } else { '?' };
    match token {
        Some(t) => format!("{path}{sep}size={size}&nextPage={}", encode_query(t)),
        None => format!("{path}{sep}size={size}"),
    }
}

impl DrataClient {
    /// Every item of a `nextPage`-paginated list, `size` per page (the op's
    /// spec `size` maximum).
    #[instrument(skip(self))]
    pub async fn get_all_next_page(&self, path: &str, size: u32) -> Result<Vec<Value>> {
        let mut all = Vec::new();
        let (items, pages) = self
            .drain_next_page(path, size, |item| {
                all.push(item.clone());
                Ok(())
            })
            .await?;
        debug!(total = items, pages, "nextPage pagination complete");
        Ok(all)
    }

    /// The one `nextPage` loop: hands each item to `sink`, follows tokens
    /// until a page has none, and returns (items, pages). Paced and capped like
    /// `drain_pages`.
    pub(crate) async fn drain_next_page<F>(&self, path: &str, size: u32, mut sink: F) -> Result<(u64, u32)>
    where
        F: FnMut(&Value) -> Result<()>,
    {
        let mut token: Option<String> = None;
        let mut seen: HashSet<String> = HashSet::new();
        let mut pages = 0u32;
        let mut items = 0u64;
        let mut last_page: Option<tokio::time::Instant> = None;

        loop {
            pages += 1;
            if pages > MAX_PAGES {
                bail!(
                    "nextPage pagination hit the {MAX_PAGES}-page cap on {path} after {items} items \
                     without a final page"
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

            let body = self.get(&page_url(path, size, token.as_deref())).await?;
            let (page_items, next) = read_page(path, pages, &body)?;
            trace!(page = pages, items = page_items.len(), "draining nextPage page");
            for item in page_items {
                sink(item)?;
                items += 1;
            }
            match next {
                NextPage::End => break,
                NextPage::Token(t) => {
                    if !seen.insert(t.clone()) {
                        bail!(
                            "nextPage pagination on {path}, page {pages}: repeated token {t:?}; \
                             the server is not making forward progress"
                        );
                    }
                    token = Some(t);
                }
            }
        }
        Ok((items, pages))
    }
}

#[cfg(test)]
mod tests;
