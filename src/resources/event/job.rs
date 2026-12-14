//! `drata event download-job create | get`: render an event as a PDF.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `create` | POST | `/events/{eventId}/download-jobs` |
//! | `get` | GET | `/events/{eventId}/download-jobs/{jobId}` |
//!
//! `create --wait` polls `get` every `POLL_INTERVAL` until the job's `status`
//! is `Completed` or `Failed` (spec `EvidenceJobStatusEnum`), printing each
//! status on stderr. `--timeout` is one deadline over every sleep and every
//! poll, including the client's own `Retry-After` waits inside a poll, so a
//! rate-limited poll cannot outlive it. `--save` (which implies `--wait` on
//! `create`) downloads the job's signed `result` URL through
//! `presigned::get_to_file`: no Drata key on that request, a partial file of
//! its own then publication, an existing file (before the request or by
//! publication time) refused unless `--force`. With `--save` the command
//! prints a summary, not the job, and every error names the job `redacted`,
//! so the URL's signature never reaches stdout or stderr.

use crate::cli::{DOWNLOAD_JOB_TIMEOUT_SECS, EventDownloadJobAction};
use crate::client::DrataClient;
use crate::client::presigned;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::output::print_value;
use crate::path;
use eyre::{Result, bail};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;
use tokio::time::Instant;
use tracing::{debug, instrument};

pub const JOBS: &str = "/events/{eventId}/download-jobs";
pub const JOB: &str = "/events/{eventId}/download-jobs/{jobId}";

/// Time between polls of `create --wait`.
pub const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// A download job's `status` (spec `EvidenceJobStatusEnum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

impl JobStatus {
    /// `Completed` and `Failed` end a job; polling stops there.
    pub fn is_terminal(self) -> bool {
        matches!(self, JobStatus::Completed | JobStatus::Failed)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            JobStatus::Pending => "Pending",
            JobStatus::Running => "Running",
            JobStatus::Completed => "Completed",
            JobStatus::Failed => "Failed",
        }
    }
}

/// `job` safe to print in an error: a string `result` (the signed URL, whose
/// query is the credential) keeps only its scheme, host and path. Pure.
pub fn redacted(job: &Value) -> Value {
    let mut out = job.clone();
    if let Some(url) = job.get("result").and_then(Value::as_str) {
        out["result"] = Value::String(format!("{}?[redacted]", presigned::redact_url(url)));
    }
    out
}

/// The job's `status`, matched case-insensitively (the spec's enum is
/// PascalCase, its field descriptions say `COMPLETED`). A missing or unknown
/// status is an error naming it: polling on a value we cannot read would never
/// end. Pure.
pub fn status_of(job: &Value) -> Result<JobStatus> {
    let Some(raw) = job.get("status").and_then(Value::as_str) else {
        bail!("download job has no string `status`: {}", redacted(job));
    };
    [
        JobStatus::Pending,
        JobStatus::Running,
        JobStatus::Completed,
        JobStatus::Failed,
    ]
    .into_iter()
    .find(|s| s.as_str().eq_ignore_ascii_case(raw))
    .ok_or_else(|| eyre::eyre!("download job has an unknown status `{raw}`"))
}

/// The job's `jobId`, non-empty. Pure.
pub fn job_id_of(job: &Value) -> Result<&str> {
    match job.get("jobId").and_then(Value::as_str) {
        Some(id) if !id.is_empty() => Ok(id),
        _ => bail!("download job response has no `jobId`: {}", redacted(job)),
    }
}

/// The signed download URL of a `Completed` job (`result`). Pure.
pub fn signed_url(job: &Value) -> Result<&str> {
    match job.get("result").and_then(Value::as_str) {
        Some(url) if !url.is_empty() => Ok(url),
        _ => bail!("download job is Completed but has no `result` URL"),
    }
}

/// An existing `dest` without `force` is refused before anything is sent.
pub fn check_dest(dest: &Path, force: bool) -> Result<()> {
    if dest.exists() && !force {
        bail!("{} already exists; pass --force to overwrite it", dest.display());
    }
    Ok(())
}

/// Poll `job_path` every `interval` from `job` until its status is terminal,
/// printing each polled status on stderr. Every sleep and every poll is cut at
/// `timeout` from the call; on expiry the error names the job id and its last
/// status.
#[instrument(skip(client, job))]
pub async fn wait_for(
    client: &DrataClient,
    job_path: &str,
    job_id: &str,
    mut job: Value,
    interval: Duration,
    timeout: Duration,
) -> Result<Value> {
    let deadline = Instant::now() + timeout;
    let expired = |status: JobStatus| {
        eyre::eyre!(
            "download job {job_id} did not finish within {}s (last status: {}); read it later with `event download-job get`",
            timeout.as_secs(),
            status.as_str()
        )
    };
    loop {
        let status = status_of(&job)?;
        if status.is_terminal() {
            debug!(job_id, status = status.as_str(), "download job finished");
            return Ok(job);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(expired(status));
        }
        tokio::time::sleep(interval.min(remaining)).await;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(expired(status));
        }
        job = match tokio::time::timeout(remaining, client.get(job_path)).await {
            Ok(polled) => polled?,
            Err(_) => return Err(expired(status)),
        };
        eprintln!("download job {job_id}: {}", status_of(&job)?.as_str());
    }
}

/// Print a job the caller waited for or asked to save. `Failed` prints the job
/// and exits 1; with `save`, a `Completed` job's PDF is downloaded and a
/// summary printed, and any other status exits 1 naming it. With `save` no job
/// prints with its signed URL: a `Failed` job prints `redacted`.
async fn finish(config: &Config, job: &Value, save: Option<&Path>, force: bool) -> Result<()> {
    let status = status_of(job)?;
    if status == JobStatus::Failed {
        let shown = if save.is_some() { redacted(job) } else { job.clone() };
        print_value(&shown, &config.output_format);
        let message = job
            .get("errorMessage")
            .and_then(Value::as_str)
            .unwrap_or("no errorMessage");
        bail!("download job {} Failed: {message}", job_id_of(job).unwrap_or("?"));
    }
    let Some(dest) = save else {
        print_value(job, &config.output_format);
        return Ok(());
    };
    if status != JobStatus::Completed {
        bail!(
            "download job {} is {}, not Completed; nothing to save",
            job_id_of(job).unwrap_or("?"),
            status.as_str()
        );
    }
    let bytes = presigned::get_to_file(signed_url(job)?, dest, force).await?;
    let summary = json!({
        "jobId": job.get("jobId"),
        "status": status.as_str(),
        "saved": dest.display().to_string(),
        "bytes": bytes,
    });
    print_value(&summary, &config.output_format);
    Ok(())
}

#[instrument(skip_all)]
pub async fn handle(
    action: &EventDownloadJobAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        EventDownloadJobAction::Create {
            event_id,
            wait,
            save,
            force,
            timeout,
        } => {
            let path = path::build(JOBS, &[&event_id])?;
            debug!(path, wait, save = save.is_some(), "event download-job create");
            client.require_writes("POST", &path)?;
            if let Some(dest) = save {
                check_dest(dest, *force)?;
            }
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let job = client.post_empty(&path).await?;
            if !*wait && save.is_none() {
                print_value(&job, &config.output_format);
                return Ok(());
            }
            let job_id = job_id_of(&job)?.to_string();
            eprintln!("download job {job_id}: {}", status_of(&job)?.as_str());
            let job_path = path::build(JOB, &[&event_id, &job_id])?;
            let timeout = Duration::from_secs(timeout.unwrap_or(DOWNLOAD_JOB_TIMEOUT_SECS));
            let job = wait_for(client, &job_path, &job_id, job, POLL_INTERVAL, timeout).await?;
            finish(config, &job, save.as_deref(), *force).await
        }
        EventDownloadJobAction::Get {
            event_id,
            job_id,
            save,
            force,
        } => {
            let path = path::build(JOB, &[&event_id, &job_id])?;
            debug!(path, save = save.is_some(), "event download-job get");
            if let Some(dest) = save {
                check_dest(dest, *force)?;
            }
            let job = client.get(&path).await?;
            match save {
                Some(dest) => finish(config, &job, Some(dest), *force).await,
                None => {
                    print_value(&job, &config.output_format);
                    Ok(())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
