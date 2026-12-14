//! Upload bytes to, or download a file from, a presigned URL (S3 and its kin).
//!
//! A presigned URL carries its own authorization in the query string, so this
//! transport is deliberately separate from `DrataClient`: its own
//! `reqwest::Client`, no Drata credential, no Drata base URL, and no redirects
//! (a redirect would replay the signed request somewhere the caller never
//! named). The caller supplies every header. Drata's `/upload-urls` needs only
//! `Content-Type`, equal to the `contentType` it was asked to sign.
//!
//! A download (`get_to_file`) writes a partial file of its own
//! (`<dest>.<uuid>.partial`, created new) and publishes it onto `dest` only
//! after the whole body arrived, so an interrupted download never leaves a
//! truncated file under the name the caller asked for, and two downloads to
//! one `dest` never share a partial file. An existing `dest` is refused unless
//! the caller forces it, both before the request and at publication: without
//! `force` the file is published by a hard link, which fails rather than
//! replace a `dest` that appeared during the download.
//!
//! The query string is the signature, so it never reaches an error message or
//! a log line: errors name the URL with its query and fragment removed, and
//! carry the server's body (S3 answers in XML, not Drata's JSON envelope) with
//! every query value of the URL scrubbed out (`scrub_query_values`), since an
//! S3 error can echo the canonical request.

use eyre::{Context, Result, bail};
use reqwest::{Client, Method, StatusCode, redirect};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use thiserror::Error;
use tracing::{debug, instrument};

/// Upper bound on a presigned transfer. Longer than the API timeout: the body
/// is a whole file, not a JSON document.
const PRESIGNED_TIMEOUT_SECS: u64 = 300;

/// A non-2xx answer from a presigned URL. `url` is already redacted.
#[derive(Debug, Error)]
#[error("presigned request failed: {status} on {method} {url}: {body}")]
pub struct PresignedError {
    pub status: StatusCode,
    pub method: String,
    pub url: String,
    pub body: String,
}

/// `url` with its query string and fragment removed, safe to print or log.
pub fn redact_url(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

/// The credential-free client: no default headers, no redirects.
fn presigned_client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(PRESIGNED_TIMEOUT_SECS))
        .redirect(redirect::Policy::none())
        .build()
        .context("Failed to build presigned HTTP client")
}

/// Send `bytes` to the presigned `url` with exactly `headers` and nothing
/// else: no `Authorization`, no redirects, no retries.
#[instrument(skip_all, fields(%method, url = redact_url(url), bytes = bytes.len()))]
pub async fn put_presigned(method: Method, url: &str, headers: &[(String, String)], bytes: Vec<u8>) -> Result<()> {
    let redacted = redact_url(url);
    debug!(%method, url = redacted, headers = headers.len(), "presigned upload");

    let http = presigned_client()?;

    let mut req = http.request(method.clone(), url);
    for (name, value) in headers {
        req = req.header(name.as_str(), value.as_str());
    }

    // reqwest's error Display embeds the full URL, signature included.
    let resp = req
        .body(bytes)
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .with_context(|| format!("presigned upload request failed: {method} {redacted}"))?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        debug!(%status, url = redacted, "presigned upload rejected");
        return Err(PresignedError {
            status,
            method: method.to_string(),
            url: redacted.to_string(),
            body: scrub_query_values(body.trim(), url),
        }
        .into());
    }

    debug!(%status, "presigned upload complete");
    Ok(())
}

/// `dest` with `.<tag>.partial` appended to its file name. Pure.
pub fn partial_path(dest: &Path, tag: &str) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(format!(".{tag}.partial"));
    PathBuf::from(name)
}

/// `body` with every query value of `url` (raw and percent-decoded) replaced
/// by `[redacted]`: an error body that echoes the signed request (S3's
/// `SignatureDoesNotMatch` carries the canonical request) must not print the
/// signature or the credential. Values shorter than 4 characters stay: they
/// are not secrets and would scrub ordinary words. Pure.
pub fn scrub_query_values(body: &str, url: &str) -> String {
    let Some(query) = url
        .split_once('?')
        .map(|(_, q)| q.split('#').next().unwrap_or_default())
    else {
        return body.to_string();
    };
    let mut values: Vec<String> = query
        .split('&')
        .map(|pair| pair.split_once('=').map_or("", |(_, v)| v).to_string())
        .collect();
    if let Ok(parsed) = reqwest::Url::parse(url) {
        values.extend(parsed.query_pairs().map(|(_, v)| v.into_owned()));
    }
    values.retain(|v| v.len() >= 4);
    // Longest first, so a value never survives as the tail of a shorter one.
    values.sort_by_key(|v| std::cmp::Reverse(v.len()));
    let mut out = body.to_string();
    for value in values {
        out = out.replace(&value, "[redacted]");
    }
    out
}

/// GET the presigned `url` and write its body to `dest`. No `Authorization`,
/// no redirects, no retries. The body goes to a partial file of this call's
/// own (`partial_path`, created new), published onto `dest` once complete; a
/// failed download removes it. An existing `dest` is an error unless `force`:
/// checked before the request (nothing is sent), and again at publication (a
/// hard link, which refuses a `dest` that appeared meanwhile). With `force`
/// the partial file is renamed over `dest`. Returns the bytes written. Errors
/// and logs name the URL without its query string.
#[instrument(skip_all, fields(url = redact_url(url), dest = %dest.display(), force))]
pub async fn get_to_file(url: &str, dest: &Path, force: bool) -> Result<u64> {
    let redacted = redact_url(url);
    debug!(url = redacted, dest = %dest.display(), force, "presigned download");
    if dest.exists() && !force {
        bail!("{} already exists; pass --force to overwrite it", dest.display());
    }

    let resp = presigned_client()?
        .get(url)
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .with_context(|| format!("presigned download request failed: GET {redacted}"))?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        debug!(%status, url = redacted, "presigned download rejected");
        return Err(PresignedError {
            status,
            method: Method::GET.to_string(),
            url: redacted.to_string(),
            body: scrub_query_values(body.trim(), url),
        }
        .into());
    }

    let partial = partial_path(dest, &uuid::Uuid::new_v4().simple().to_string());
    let published = match write_body(resp, &partial, redacted).await {
        Ok(bytes) => publish(&partial, dest, force).map(|()| bytes),
        Err(e) => Err(e),
    };
    if published.is_err() {
        // Best effort: the download already failed; a leftover partial file
        // is named as such and never mistaken for the result.
        let _ = std::fs::remove_file(&partial);
    }
    let bytes = published?;
    debug!(bytes, dest = %dest.display(), "presigned download complete");
    Ok(bytes)
}

/// Move a complete `partial` onto `dest`. With `force`, a rename that replaces
/// any `dest`. Without it, a hard link that fails if `dest` exists (another
/// writer created it during the download), then the partial name is removed.
fn publish(partial: &Path, dest: &Path, force: bool) -> Result<()> {
    if force {
        return std::fs::rename(partial, dest)
            .with_context(|| format!("Failed to move {} onto {}", partial.display(), dest.display()));
    }
    match std::fs::hard_link(partial, dest) {
        Ok(()) => {
            std::fs::remove_file(partial).with_context(|| format!("Failed to remove {}", partial.display()))?;
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => bail!(
            "{} appeared during the download; not replacing it (pass --force to overwrite it)",
            dest.display()
        ),
        Err(e) => Err(e).with_context(|| format!("Failed to publish {} as {}", partial.display(), dest.display())),
    }
}

/// Stream a response body into a new file at `path`, returning the bytes
/// written.
async fn write_body(mut resp: reqwest::Response, path: &Path, redacted: &str) -> Result<u64> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("Failed to create {}", path.display()))?;
    let mut bytes = 0u64;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)
        .with_context(|| format!("presigned download interrupted: GET {redacted}"))?
    {
        file.write_all(&chunk)
            .with_context(|| format!("Failed to write {}", path.display()))?;
        bytes += chunk.len() as u64;
    }
    file.flush()
        .with_context(|| format!("Failed to flush {}", path.display()))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
