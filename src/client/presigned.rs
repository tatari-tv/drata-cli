//! Upload bytes to, or download a file from, a presigned URL (S3 and its kin).
//!
//! A presigned URL carries its own authorization in the query string, so this
//! transport is deliberately separate from `DrataClient`: its own
//! `reqwest::Client`, no Drata credential, no Drata base URL, and no redirects
//! (a redirect would replay the signed request somewhere the caller never
//! named). The caller supplies every header. Drata's `/upload-urls` needs only
//! `Content-Type`, equal to the `contentType` it was asked to sign.
//!
//! A download (`get_to_file`) writes `<dest>.partial` and renames it onto
//! `dest` only after the whole body arrived, so an interrupted download never
//! leaves a truncated file under the name the caller asked for. An existing
//! `dest` is refused unless the caller forces it.
//!
//! The query string is the signature, so it never reaches an error message or
//! a log line: errors name the URL with its query and fragment removed, and
//! carry the server's raw body (S3 answers in XML, not Drata's JSON envelope).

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
            body: body.trim().to_string(),
        }
        .into());
    }

    debug!(%status, "presigned upload complete");
    Ok(())
}

/// `dest` with `.partial` appended to its file name. Pure.
pub fn partial_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".partial");
    PathBuf::from(name)
}

/// GET the presigned `url` and write its body to `dest`. No `Authorization`,
/// no redirects, no retries. The body goes to `<dest>.partial`, renamed onto
/// `dest` once complete; a failed download removes the partial file. An
/// existing `dest` is an error (nothing is requested) unless `force`. Returns
/// the bytes written. Errors and logs name the URL without its query string.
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
            body: body.trim().to_string(),
        }
        .into());
    }

    let partial = partial_path(dest);
    let written = write_body(resp, &partial, redacted).await;
    let bytes = match written {
        Ok(n) => n,
        Err(e) => {
            // Best effort: the download already failed; a leftover partial
            // file is named as such and never mistaken for the result.
            let _ = std::fs::remove_file(&partial);
            return Err(e);
        }
    };
    std::fs::rename(&partial, dest)
        .with_context(|| format!("Failed to move {} onto {}", partial.display(), dest.display()))?;
    debug!(bytes, dest = %dest.display(), "presigned download complete");
    Ok(bytes)
}

/// Stream a response body into a new file at `path`, returning the bytes
/// written.
async fn write_body(mut resp: reqwest::Response, path: &Path, redacted: &str) -> Result<u64> {
    let mut file = std::fs::File::create(path).with_context(|| format!("Failed to create {}", path.display()))?;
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
