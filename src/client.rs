//! HTTP client for the Drata-company APIs: the Drata GRC API and SafeBase.
//!
//! `serde_json::Value` is the wire currency: every verb returns `Value`,
//! request bodies are built with `json!`. Adapted from `pagerduty-cli`'s
//! `client.rs`. What differs per API (base URL, auth header, redirect policy)
//! comes from `Backend`. The rest:
//!
//! - **Cursor pagination (Drata v2).** Drata list endpoints return
//!   `{ "data": [...], "pagination": { "cursor": <string|null> } }`. We loop
//!   sending `?cursor=<c>`, accumulate `data[]`, and stop when
//!   `pagination.cursor` is null. Hardened against a misbehaving server:
//!   a repeated cursor (no forward progress) aborts, and a max-page bound caps
//!   total requests.
//! - **Write guardrail.** Any non-GET request fails closed unless the client
//!   was built write-enabled (`allow_writes: true` on the resolved credential).
//!   This is a property of the key, not the profile name.
//! - **Multipart uploads.** `post_multipart` sends a `multipart/form-data`
//!   request (for the 10 ops that require it) through the same write guardrail
//!   and instrumentation machinery.
//! - **NDJSON streaming.** `stream_all` drains cursor-paginated results,
//!   writing one JSON object per line to a `Write` impl instead of buffering.
//! - **Page-number pagination (SafeBase).** `pages` drives SafeBase's three
//!   paged list ops from a per-op descriptor; the cursor loop here is Drata's.
//! - **SafeBase envelope.** A SafeBase 2xx must carry `{"ok": true, ...}`; a
//!   2xx with `ok: false` or no boolean `ok` is an `EnvelopeError` carrying
//!   the body. The response is returned whole: callers read `result` only
//!   when it is present (nine ops answer `{"ok": true}` alone).

use crate::backend::Backend;
use budget::Budget;
use error::format_api_error;
use eyre::{Context, Result, bail};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use reqwest::header::{HeaderName, HeaderValue};
use reqwest::{Client, Method, StatusCode};
use serde_json::Value;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;
use thiserror::Error;
use tokio::time::sleep;
use tracing::{debug, instrument, trace, warn};

/// Typed Drata API error. Lets callers (like `try_get`) pattern-match on HTTP
/// status via `eyre::Report::downcast_ref::<ApiError>()`, while still printing
/// the same human-readable message the `bail!` path produced.
#[derive(Debug, Error)]
#[error("{formatted}")]
pub struct ApiError {
    pub status: StatusCode,
    pub body: String,
    pub formatted: String,
}

/// A SafeBase 2xx whose body breaks the `{ok, result}` envelope: `ok` is
/// `false`, or there is no boolean `ok`. Never read as success.
#[derive(Debug, Error)]
#[error("{formatted}")]
pub struct EnvelopeError {
    pub status: StatusCode,
    pub body: String,
    pub formatted: String,
}

/// A 2xx whose body was read whole but is not JSON. Typed so a caller can
/// tell "the server answered, unreadably" from "the server said no": the
/// SafeBase upload treats it as an open outcome and looks the document up.
#[derive(Debug, Error)]
#[error("Failed to parse response JSON from {method} {url} ({status})")]
pub struct UnparsableBodyError {
    pub status: StatusCode,
    pub method: String,
    pub url: String,
    #[source]
    pub source: serde_json::Error,
}

/// Raised when a non-GET request is attempted on a client whose resolved
/// credential is not write-enabled. Fails closed: writes are off by default.
/// Names the backend whose credential blocked the write.
#[derive(Debug, Error)]
#[error(
    "write blocked: the active {backend} credential is not write-enabled.\n\
     Non-GET requests ({method} {path}) require a credential with `allow-writes: true`.\n\
     Set it on the active profile in credentials.json, or pass --allow-writes."
)]
pub struct WriteGuardError {
    pub backend: Backend,
    pub method: String,
    pub path: String,
}

/// A single named file part of a multipart/form-data body. `field` is the form
/// field name the endpoint expects (`file`, `files`, `externalEvidence`, ...);
/// `path` is the local file to read and send.
#[derive(Debug, Clone)]
pub struct FilePart {
    pub field: String,
    pub path: PathBuf,
}

/// A multipart/form-data body: named file parts plus scalar text fields.
///
/// Drata's upload endpoints vary in both the file field name and the required
/// scalar fields, so each caller builds the exact shape for its endpoint rather
/// than relying on a single hard-coded `file` part.
#[derive(Debug, Default)]
pub struct Multipart {
    pub files: Vec<FilePart>,
    pub fields: Vec<(String, String)>,
}

impl Multipart {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build a body with a single file part under `field`.
    pub fn single(field: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        let mut form = Self::new();
        form.add_file(field, path);
        form
    }

    /// Append a file part under the form field name `field`.
    pub fn add_file(&mut self, field: impl Into<String>, path: impl Into<PathBuf>) -> &mut Self {
        self.files.push(FilePart {
            field: field.into(),
            path: path.into(),
        });
        self
    }

    /// Append a scalar text field.
    pub fn add_field(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.fields.push((name.into(), value.into()));
        self
    }

    /// Append a scalar text field only when `value` is `Some`.
    pub fn add_opt_field(&mut self, name: impl Into<String>, value: Option<impl Into<String>>) -> &mut Self {
        if let Some(v) = value {
            self.fields.push((name.into(), v.into()));
        }
        self
    }

    /// Append every key of a merged JSON body as text fields: a string as is,
    /// a number or boolean as its JSON text, an array as one field per element
    /// under the same name. A `null` or an object has no multipart form, so it
    /// is an error naming the key rather than a silently dropped field.
    pub fn add_body_fields(&mut self, body: &Value) -> Result<&mut Self> {
        let Some(map) = body.as_object() else {
            bail!("a multipart body needs a JSON object of fields");
        };
        for (key, value) in map {
            let items: Vec<&Value> = match value {
                Value::Array(items) => items.iter().collect(),
                other => vec![other],
            };
            for item in items {
                let text = match item {
                    Value::String(s) => s.clone(),
                    Value::Number(_) | Value::Bool(_) => item.to_string(),
                    Value::Null => {
                        bail!("`{key}` is null: a multipart upload cannot send null; drop --file to send JSON")
                    }
                    Value::Array(_) | Value::Object(_) => {
                        bail!("`{key}` holds an object: a multipart upload cannot send it; drop --file to send JSON")
                    }
                };
                self.fields.push((key.clone(), text));
            }
        }
        Ok(self)
    }

    /// True when the body carries no files and no fields.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.fields.is_empty()
    }
}

/// A file part with its bytes read into memory, ready to (re)build a reqwest
/// `Part` on each retry attempt.
struct LoadedPart {
    field: String,
    file_name: String,
    mime: String,
    bytes: Vec<u8>,
}

/// Characters that must be percent-encoded in query parameter values.
/// RFC 3986 §3.4 reserved set plus `+`/`=`/`&` which carry parser meaning.
const QUERY_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'<')
    .add(b'>')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}')
    .add(b'&')
    .add(b'+')
    .add(b'=');

/// Percent-encode a string for safe use as a URL query parameter value.
pub fn encode_query(value: &str) -> String {
    utf8_percent_encode(value, QUERY_ENCODE_SET).to_string()
}

/// Characters that must be percent-encoded in one path segment: the query set
/// plus the separators `/` and `?` and the escape `%`. `:` stays literal, so a
/// `name:<draft name>` test id reads as the spec writes it.
const PATH_SEGMENT_ENCODE_SET: &AsciiSet = &QUERY_ENCODE_SET.add(b'/').add(b'?').add(b'%');

/// Percent-encode a string for use as one URL path segment, so a free-text id
/// cannot add segments or start the query string.
pub fn encode_path_segment(value: &str) -> String {
    utf8_percent_encode(value, PATH_SEGMENT_ENCODE_SET).to_string()
}

const MAX_RETRY_ATTEMPTS: u32 = 3;
const DEFAULT_RETRY_DELAY_SECS: u64 = 5;
/// Upper bound on a server-provided `Retry-After`. A hostile or buggy server
/// could otherwise stall the CLI for hours despite bounded attempts. 60s was too
/// low: the v0.2.0 shakedown saw Drata's edge send `Retry-After: 162`, so every
/// capped retry landed inside the block and all three attempts were wasted.
const MAX_RETRY_DELAY_SECS: u64 = 300;
const REQUEST_TIMEOUT_SECS: u64 = 30;
/// Minimum spacing between page requests in one cursor drain: 400/min, under
/// Drata's 500/min per-IP limit with room for other calls.
const MIN_PAGE_INTERVAL: Duration = Duration::from_millis(150);
/// Hard cap on pages drained by cursor pagination, so a server that never
/// returns a null cursor cannot loop forever. At a 500 page size this is 5M items.
const MAX_PAGES: u32 = 10_000;

/// Whether `send_inner` retries an HTTP 429.
///
/// `Default` retries up to `MAX_RETRY_ATTEMPTS` times, honoring `Retry-After`.
/// `Never` sends once and returns the 429 as an `ApiError` carrying the
/// server's body: for ops where 429 means "not now" (a post-run cooldown), not
/// "slow down".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retry429 {
    Default,
    Never,
}

/// The client for both Drata-company APIs: the Drata GRC API and SafeBase.
/// `Backend` picks which one, and with it the base URL, the auth header and
/// the redirect policy. The name stays `DrataClient` because SafeBase is a
/// Drata product and the binary is `drata`.
pub struct DrataClient {
    http: Client,
    backend: Backend,
    base_url: String,
    /// The backend's auth header, built once from the key. The only auth
    /// header any request carries.
    auth: (HeaderName, HeaderValue),
    /// Whether the resolved credential is write-enabled. When false, every
    /// non-GET request fails closed via the write guardrail.
    allow_writes: bool,
    /// Minimum spacing between page requests in one cursor drain.
    page_interval: Duration,
    /// Client-wide 429 policy (`--no-retry-429`). `Never` overrides every
    /// call's own policy, multipart included; `Default` leaves each call's own.
    retry_429: Retry429,
    /// The host-wide request budget every send draws a token from. `None`
    /// for a client built directly (library and test code); `lib.rs::run`
    /// attaches one, so every request the binary sends is budgeted.
    budget: Option<Budget>,
}

impl DrataClient {
    /// Build a client for `backend`. `region` selects the Drata base URL
    /// (default us); SafeBase has one and rejects any `region`. `allow_writes`
    /// is a property of the resolved credential: a non-GET request on a
    /// `false` client fails closed. Returns `Err` for an unknown region or a
    /// key that cannot be sent as a header.
    #[instrument(skip(api_key))]
    pub fn new(backend: Backend, api_key: String, region: Option<&str>, allow_writes: bool) -> Result<Self> {
        debug!(%backend, ?region, allow_writes, "building DrataClient");
        let base_url = backend.base_url(region)?.to_string();
        // Debug builds only: lets a test run the built binary against a mock
        // server. A release binary has no way to redirect the credential.
        #[cfg(debug_assertions)]
        let base_url = std::env::var("DRATA_TEST_BASE_URL").unwrap_or(base_url);
        let auth = backend.auth_header(&api_key)?;
        let http = Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .redirect(backend.redirect_policy())
            .build()
            .context("Failed to build HTTP client")?;

        Ok(Self {
            http,
            backend,
            base_url,
            auth,
            allow_writes,
            page_interval: MIN_PAGE_INTERVAL,
            retry_429: Retry429::Default,
            budget: None,
        })
    }

    /// Set the client-wide 429 policy. `Never` makes every request, multipart
    /// included, fail at once on a 429 with the `Retry-After` named.
    pub fn with_retry_429(mut self, retry_429: Retry429) -> Self {
        self.retry_429 = retry_429;
        self
    }

    /// Draw every send attempt, retries included, from `budget`.
    pub fn with_budget(mut self, budget: Budget) -> Self {
        self.budget = Some(budget);
        self
    }

    /// The one place a request to Drata or SafeBase leaves the process: take
    /// a token from the budget (when one is attached), then send. Called once
    /// per attempt, so a retry costs a token like any other request.
    /// `failure` labels a send error; a budget error keeps its own message.
    async fn transmit(&self, req: reqwest::RequestBuilder, failure: &'static str) -> Result<reqwest::Response> {
        if let Some(budget) = &self.budget {
            budget.acquire().await?;
        }
        req.send().await.context(failure)
    }

    /// The policy one request runs under: `Never` if the call or the client
    /// says `Never`, else `Default`.
    fn effective_retry(&self, call: Retry429) -> Retry429 {
        if call == Retry429::Never || self.retry_429 == Retry429::Never {
            Retry429::Never
        } else {
            Retry429::Default
        }
    }

    /// Override the base URL. The wiremock test seam.
    pub fn with_base_url(mut self, url: String) -> Self {
        self.base_url = url;
        self
    }

    /// Replace the request timeout (default `REQUEST_TIMEOUT_SECS`), rebuilding
    /// the HTTP client with the backend's redirect policy. A test seam: a
    /// timed-out request is otherwise a 30 s wait.
    pub fn with_timeout(mut self, timeout: Duration) -> Result<Self> {
        self.http = Client::builder()
            .timeout(timeout)
            .redirect(self.backend.redirect_policy())
            .build()
            .context("Failed to build HTTP client")?;
        Ok(self)
    }

    /// Override the page pacing interval. A test seam: a long interval makes
    /// pacing measurable over local request latency.
    #[cfg(test)]
    pub(crate) fn with_page_interval(mut self, interval: Duration) -> Self {
        self.page_interval = interval;
        self
    }

    /// The API this client talks to.
    pub fn backend(&self) -> Backend {
        self.backend
    }

    /// Whether this client may issue mutating requests.
    pub fn allow_writes(&self) -> bool {
        self.allow_writes
    }

    /// `Err(WriteGuardError)` when `method` mutates (anything but GET) and the
    /// credential is not write-enabled. Every mutating handler calls this
    /// before any preamble or confirm prompt, so a read-only key never sees a
    /// prompt for a write it cannot make. `send_inner` calls it again at send
    /// time: the backstop for any path that skips the handler check.
    pub fn require_writes(&self, method: &str, path: &str) -> Result<()> {
        if method.eq_ignore_ascii_case("GET") {
            return Ok(());
        }
        self.require_writes_always(method, path)
    }

    /// The write guard with no GET exemption: a multipart body is a write
    /// whatever its method.
    fn require_writes_always(&self, method: &str, path: &str) -> Result<()> {
        if self.allow_writes {
            return Ok(());
        }
        warn!(backend = %self.backend, method, path, "write blocked: credential not write-enabled");
        Err(WriteGuardError {
            backend: self.backend,
            method: method.to_uppercase(),
            path: path.to_string(),
        }
        .into())
    }

    /// Turn a non-429 response into the call's result. A non-2xx is an
    /// `ApiError` formatted by `format_api_error` (content type included, so a
    /// non-JSON page prints one line). A 2xx whose body was read and is empty
    /// (nothing but whitespace) is `Null`, whatever the status (204, or a 200/201 with
    /// nothing in it). A 2xx whose body failed to read is an error, never
    /// `Null`; any other 2xx body must parse as JSON (`UnparsableBodyError`).
    async fn read_response(&self, method: &Method, url: &str, resp: reqwest::Response) -> Result<Value> {
        let status = resp.status();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let read = resp.text().await;

        if !status.is_success() {
            // The status is the answer; a body that fails to read only costs the detail.
            let body = read.unwrap_or_else(|e| {
                warn!(%method, %url, %status, error = %e, "error body unreadable");
                String::new()
            });
            debug!(%method, %url, %status, body = %body, "API request failed");
            return Err(ApiError {
                status,
                formatted: format_api_error(method, url, status, content_type.as_deref(), &body),
                body,
            }
            .into());
        }

        // A 2xx whose body never arrived whole (truncated, timed out) is not
        // an empty body: the read error is the result.
        let body =
            read.with_context(|| format!("Failed to read the response body from {} {} ({})", method, url, status))?;

        if body.trim().is_empty() {
            debug!(%status, "empty success body");
            // 204 is the one status that promises no body, envelope or not.
            if status == StatusCode::NO_CONTENT {
                return Ok(Value::Null);
            }
            return self.check_envelope(method, url, status, Value::Null);
        }

        let json: Value = serde_json::from_str(&body).map_err(|source| UnparsableBodyError {
            status,
            method: method.to_string(),
            url: url.to_string(),
            source,
        })?;
        debug!(%status, "request succeeded");
        self.check_envelope(method, url, status, json)
    }

    /// Shared request machinery: builds the request, sends it, retries 429
    /// with `Retry-After` (bounded) unless `retry` is `Retry429::Never`, maps
    /// an empty 2xx body to `Value::Null`, and parses error bodies through
    /// `format_api_error`. The write guardrail is enforced here so every
    /// mutating path is covered, including `raw`.
    #[instrument(skip(self, body), fields(%method, %path, ?retry))]
    async fn send_inner(&self, method: Method, path: &str, body: Option<Value>, retry: Retry429) -> Result<Value> {
        self.require_writes(method.as_str(), path)?;

        let retry = self.effective_retry(retry);
        let url = format!("{}{}", self.base_url, path);
        let mut attempts = 0u32;

        loop {
            attempts += 1;

            let mut req = self
                .http
                .request(method.clone(), &url)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .header(self.auth.0.clone(), self.auth.1.clone());

            if let Some(ref b) = body {
                req = req.json(b);
            }

            let resp = self.transmit(req, "HTTP request failed").await?;
            let status = resp.status();

            if status == StatusCode::TOO_MANY_REQUESTS && retry == Retry429::Default {
                if attempts > MAX_RETRY_ATTEMPTS {
                    bail!(
                        "rate limited (HTTP 429) after {attempts} attempts, last Retry-After: {}",
                        retry_after_display(&resp)
                    );
                }
                let delay = retry_delay(resp.headers().get("Retry-After").and_then(|v| v.to_str().ok()));
                announce_retry(delay, attempts);
                warn!(delay, attempts, max = MAX_RETRY_ATTEMPTS, "rate limited, retrying");
                sleep(Duration::from_secs(delay)).await;
                continue;
            }

            // debug! (not warn!) on failure: this path also fires for the 404s
            // that `try_get` deliberately swallows as "not found", so warning
            // here would cry wolf on every expected-miss lookup.
            return self.read_unretried(&method, &url, resp).await;
        }
    }

    /// Send a multipart/form-data request. Used for the upload operations
    /// identified by `spec::Operation.multipart`. The write guardrail applies:
    /// the client must be write-enabled.
    ///
    /// Drata's upload endpoints differ in both the file field name (`file`,
    /// `files`, `externalEvidence`) and the scalar fields they require, so the
    /// caller supplies the exact shape via `Multipart` rather than a single
    /// hard-coded `file` part. Retries on 429 with `Retry-After` (bounded),
    /// matching `send_inner`'s contract.
    #[instrument(skip(self, form), fields(%method, %path))]
    pub async fn send_multipart(&self, method: Method, path: &str, form: &Multipart) -> Result<Value> {
        debug!(%method, path, files = form.files.len(), fields = form.fields.len(), "multipart request");

        // Multipart always carries a body: guarded whatever the method.
        self.require_writes_always(method.as_str(), path)?;

        // Read every file part upfront. reqwest consumes the `Form` on send, so
        // the retry loop rebuilds it each attempt from these buffered bytes.
        let mut loaded: Vec<LoadedPart> = Vec::with_capacity(form.files.len());
        for fp in &form.files {
            let bytes = std::fs::read(&fp.path)
                .with_context(|| format!("Failed to read upload file `{}`", fp.path.display()))?;
            let file_name = fp
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("upload")
                .to_string();
            let mime = mime_guess::from_path(&fp.path).first_or_octet_stream().to_string();
            trace!(field = %fp.field, file = %fp.path.display(), bytes = bytes.len(), %mime, "loaded multipart file part");
            loaded.push(LoadedPart {
                field: fp.field.clone(),
                file_name,
                mime,
                bytes,
            });
        }

        let retry = self.effective_retry(Retry429::Default);
        let url = format!("{}{}", self.base_url, path);
        let mut attempts = 0u32;

        loop {
            attempts += 1;

            let mut multipart = reqwest::multipart::Form::new();
            for (name, value) in &form.fields {
                multipart = multipart.text(name.clone(), value.clone());
            }
            for part in &loaded {
                let file_part = reqwest::multipart::Part::bytes(part.bytes.clone())
                    .file_name(part.file_name.clone())
                    .mime_str(&part.mime)
                    .context("Failed to set MIME type on multipart part")?;
                multipart = multipart.part(part.field.clone(), file_part);
            }

            let req = self
                .http
                .request(method.clone(), &url)
                .header("Accept", "application/json")
                .header(self.auth.0.clone(), self.auth.1.clone())
                .multipart(multipart);
            let resp = self.transmit(req, "Multipart HTTP request failed").await?;

            let status = resp.status();

            if status == StatusCode::TOO_MANY_REQUESTS && retry == Retry429::Default {
                if attempts > MAX_RETRY_ATTEMPTS {
                    bail!(
                        "rate limited (HTTP 429) after {attempts} attempts (multipart), last Retry-After: {}",
                        retry_after_display(&resp)
                    );
                }
                let delay = retry_delay(resp.headers().get("Retry-After").and_then(|v| v.to_str().ok()));
                announce_retry(delay, attempts);
                warn!(
                    delay,
                    attempts,
                    max = MAX_RETRY_ATTEMPTS,
                    "rate limited on multipart, retrying"
                );
                sleep(Duration::from_secs(delay)).await;
                continue;
            }

            return self.read_unretried(&method, &url, resp).await;
        }
    }

    /// Read a response that is not going to be retried. A 429 here (policy
    /// `Never`) keeps its `ApiError`, wrapped with the status and the
    /// server's `Retry-After` so the failure names itself; the header is read
    /// before `read_response` consumes the response.
    async fn read_unretried(&self, method: &Method, url: &str, resp: reqwest::Response) -> Result<Value> {
        if resp.status() != StatusCode::TOO_MANY_REQUESTS {
            return self.read_response(method, url, resp).await;
        }
        let retry_after = retry_after_display(&resp);
        self.read_response(method, url, resp).await.map_err(|e| {
            e.wrap_err(format!(
                "rate limited (HTTP 429), Retry-After: {retry_after}, not retried"
            ))
        })
    }

    /// POST a multipart/form-data request. Convenience wrapper around
    /// `send_multipart` for upload operations that use POST.
    #[instrument(skip(self, form), fields(%path))]
    pub async fn post_multipart(&self, path: &str, form: &Multipart) -> Result<Value> {
        self.send_multipart(Method::POST, path, form).await
    }

    /// PUT a multipart/form-data request. Used for update operations where the
    /// spec specifies a PUT with `multipart/form-data` (e.g. evidence update).
    #[instrument(skip(self, form), fields(%path))]
    pub async fn put_multipart(&self, path: &str, form: &Multipart) -> Result<Value> {
        self.send_multipart(Method::PUT, path, form).await
    }

    #[instrument(skip(self))]
    pub async fn get(&self, path: &str) -> Result<Value> {
        self.send_inner(Method::GET, path, None, Retry429::Default).await
    }

    /// GET a resource, returning `Ok(None)` on HTTP 404. All other errors
    /// propagate. Used for fallback lookups where a missing resource is a
    /// legitimate signal.
    #[instrument(skip(self))]
    pub async fn try_get(&self, path: &str) -> Result<Option<Value>> {
        not_found_as_none(self.send_inner(Method::GET, path, None, Retry429::Default).await)
    }

    /// `try_get` sent exactly once: a 429 comes back as an `ApiError` instead
    /// of being retried. For a lookup that must not repeat (the SafeBase
    /// upload's recovery GET after an unanswered step 3).
    #[instrument(skip(self))]
    pub async fn try_get_once(&self, path: &str) -> Result<Option<Value>> {
        not_found_as_none(self.send_inner(Method::GET, path, None, Retry429::Never).await)
    }

    #[instrument(skip(self, body))]
    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send_inner(Method::POST, path, Some(body), Retry429::Default).await
    }

    /// POST with no body, sent exactly once: a 429 comes back as an `ApiError`
    /// carrying the server's body instead of being retried. For ops where 429
    /// means "not now" (a post-run cooldown), not "slow down".
    #[instrument(skip(self))]
    pub async fn post_once(&self, path: &str) -> Result<Value> {
        self.send_inner(Method::POST, path, None, Retry429::Never).await
    }

    /// POST with no request body, for ops whose spec declares none (event
    /// download-job create). A 429 is retried like any other call: the server
    /// did not act on it.
    #[instrument(skip(self))]
    pub async fn post_empty(&self, path: &str) -> Result<Value> {
        self.send_inner(Method::POST, path, None, Retry429::Default).await
    }

    #[instrument(skip(self, body))]
    pub async fn put(&self, path: &str, body: Value) -> Result<Value> {
        self.send_inner(Method::PUT, path, Some(body), Retry429::Default).await
    }

    /// PUT sent exactly once: a 429 comes back as an `ApiError` instead of
    /// being retried. For a create whose resend could make a second resource
    /// (SafeBase `PUT /documents/upload`).
    #[instrument(skip(self, body))]
    pub async fn put_once(&self, path: &str, body: Value) -> Result<Value> {
        self.send_inner(Method::PUT, path, Some(body), Retry429::Never).await
    }

    #[instrument(skip(self, body))]
    pub async fn patch(&self, path: &str, body: Value) -> Result<Value> {
        self.send_inner(Method::PATCH, path, Some(body), Retry429::Default)
            .await
    }

    /// DELETE, with a JSON body for the ops whose spec requires one (Drata's
    /// agent review `assessment-runs/current` takes `{}`; SafeBase
    /// `DELETE /accounts/{id}/members` takes the emails to remove).
    #[instrument(skip(self, body))]
    pub async fn delete(&self, path: &str, body: Option<Value>) -> Result<Value> {
        self.send_inner(Method::DELETE, path, body, Retry429::Default).await
    }

    /// Generic passthrough for the `raw` namespace. Non-GET is subject to the
    /// same write guardrail as the typed verbs.
    #[instrument(skip(self, body))]
    pub async fn raw(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let m = Method::from_str(&method.to_uppercase()).map_err(|_| eyre::eyre!("Invalid HTTP method: {}", method))?;
        self.send_inner(m, path, body, Retry429::Default).await
    }
}

impl DrataClient {
    /// SafeBase answers every success as `{"ok": true, ...}`. A 2xx with
    /// `ok: false`, or with no boolean `ok`, is an `EnvelopeError` carrying the
    /// body, never a success. Drata bodies pass through untouched.
    fn check_envelope(&self, method: &Method, url: &str, status: StatusCode, json: Value) -> Result<Value> {
        if self.backend != Backend::Safebase {
            return Ok(json);
        }
        let problem = match json.get("ok") {
            Some(Value::Bool(true)) => return Ok(json),
            Some(Value::Bool(false)) => "`ok` is false",
            _ => "no boolean `ok`",
        };
        let body = json.to_string();
        warn!(%method, %url, %status, problem, "SafeBase envelope rejected");
        Err(EnvelopeError {
            status,
            formatted: format!(
                "{} response on {} {} broke the envelope ({}): {}",
                self.backend, method, url, problem, body
            ),
            body,
        }
        .into())
    }
}

/// A GET's result with HTTP 404 turned into `Ok(None)`; every other error
/// propagates.
fn not_found_as_none(result: Result<Value>) -> Result<Option<Value>> {
    match result {
        Ok(v) => Ok(Some(v)),
        Err(e) => match e.downcast_ref::<ApiError>() {
            Some(api_err) if api_err.status == StatusCode::NOT_FOUND => Ok(None),
            _ => Err(e),
        },
    }
}

/// Seconds to wait after a 429: the server's `Retry-After` when it parses,
/// else the default, never past `MAX_RETRY_DELAY_SECS`.
fn retry_delay(retry_after: Option<&str>) -> u64 {
    retry_after
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_RETRY_DELAY_SECS)
        .min(MAX_RETRY_DELAY_SECS)
}

/// The response's `Retry-After` for an error message: `<value>s` when the
/// header is present (the server sends integer seconds), else `absent`.
fn retry_after_display(resp: &reqwest::Response) -> String {
    match resp.headers().get("Retry-After").and_then(|v| v.to_str().ok()) {
        Some(v) => format!("{}s", v.trim()),
        None => "absent".to_string(),
    }
}

/// A 429 wait can run minutes; the `warn!` goes only to the log file, so say
/// it on stderr too or the terminal looks hung.
fn announce_retry(delay: u64, attempts: u32) {
    eprintln!(
        "drata: rate limited, waiting {}s before retry {}/{}",
        delay, attempts, MAX_RETRY_ATTEMPTS
    );
}

pub mod budget;
mod cursor;
pub use cursor::CURSOR_SIZE_MAX;
mod error;
mod next;
pub mod pages;
pub mod presigned;

#[cfg(test)]
mod tests;
