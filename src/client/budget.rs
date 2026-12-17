//! The host-wide request budget: one token bucket per backend and region,
//! shared by every `drata` process on the host through a file under the XDG
//! cache dir.
//!
//! [`take`] is the pure bucket: the clock is its `now_ms` argument, so a test
//! drives it with fixed times. [`Budget::acquire`] is the store around it:
//! lock the sibling `<key>.lock`, read `<key>.json`, take a token or learn the
//! wait, write the state atomically on an admit or a re-anchored clock
//! (nothing on a plain wait), unlock, and sleep outside the lock before trying
//! again.
//!
//! The lock is a sibling file, never the state file: the atomic write renames
//! a new inode over the state, which would orphan a lock held on the old one.
//! The lock is never held across a sleep or a request.
//!
//! A missing state file is a full bucket. One that does not parse, or holds a
//! negative or non-finite count, is an error naming the file: a corrupt
//! budget never means "unlimited".

use crate::backend::Backend;
use eyre::{Context, Result, bail, eyre};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::time::sleep;
use tracing::debug;

/// The most tokens a bucket holds, so at most this many requests go at once.
/// A rate under this caps the burst at the rate itself.
pub const BURST: u32 = 10;
/// The rate when neither `--requests-per-minute` nor
/// `DRATA_REQUESTS_PER_MINUTE` sets one: half Drata's documented per-IP limit,
/// leaving room for other callers on the IP.
pub const DEFAULT_REQUESTS_PER_MINUTE: u32 = 250;
/// The highest rate the flag and env var accept. A full bucket admits `BURST`
/// on top of a minute's refill, so the cap is Drata's documented per-IP limit
/// (500) less `BURST`: no 60s window can exceed the limit.
pub const MAX_REQUESTS_PER_MINUTE: u32 = 500 - BURST;
/// How often a held lock is retried.
const LOCK_RETRY: Duration = Duration::from_millis(50);
/// How long a held lock is waited for before it is a named error.
const LOCK_DEADLINE: Duration = Duration::from_secs(10);
const MS_PER_MINUTE: f64 = 60_000.0;

/// One bucket's persisted state: the tokens left at the last refill, and the
/// wall-clock epoch milliseconds of that refill (an `Instant` cannot be
/// persisted).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) struct State {
    pub(crate) tokens: f64,
    pub(crate) at_ms: u64,
}

/// What one draw on the bucket gets: a token now, or the time until one refills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    Admit,
    Wait(Duration),
}

/// The bucket's capacity at `per_minute`: `BURST`, or the rate when lower.
pub(crate) fn burst(per_minute: u32) -> u32 {
    BURST.min(per_minute)
}

/// Refill `state` to `now_ms` at `per_minute`, capped at the burst, then take
/// one token (`Admit`) or say how long until one is there (`Wait`, at least
/// 1ms). A `now_ms` before the last refill (the clock moved back) refills
/// nothing and re-anchors at `now_ms`, so refill resumes at once rather than
/// freezing until the clock catches up. `per_minute` must be at least 1.
pub(crate) fn take(state: &mut State, per_minute: u32, now_ms: u64) -> Decision {
    let rate = f64::from(per_minute);
    let cap = f64::from(burst(per_minute));
    let refilled = match now_ms.checked_sub(state.at_ms) {
        // u64 ms to f64 is exact below 2^53 ms (285,000 years).
        Some(elapsed) => state.tokens + elapsed as f64 * rate / MS_PER_MINUTE,
        None => state.tokens,
    };
    state.tokens = refilled.min(cap);
    state.at_ms = now_ms;
    if state.tokens >= 1.0 {
        state.tokens -= 1.0;
        return Decision::Admit;
    }
    // Multiply before dividing, so a whole-token wait is exact (60000/250 = 240).
    let wait_ms = ((1.0 - state.tokens) * MS_PER_MINUTE / rate).ceil();
    // `as` saturates; the max keeps a rounding sliver from being a zero wait.
    Decision::Wait(Duration::from_millis((wait_ms as u64).max(1)))
}

/// The bucket key for a backend: `drata-<region>` with the resolved region
/// lowercased (`EU` and `eu` share one endpoint, so one bucket), or `safebase`.
pub fn key(backend: Backend, region: Option<&str>) -> String {
    match backend {
        Backend::Drata => format!(
            "drata-{}",
            region.unwrap_or(crate::config::DEFAULT_REGION).to_ascii_lowercase()
        ),
        Backend::Safebase => "safebase".to_string(),
    }
}

/// A file-backed bucket every `drata` process on the host draws from: state at
/// `<dir>/<key>.json`, lock at `<dir>/<key>.lock`. Nothing touches the disk
/// until the first `acquire`.
#[derive(Debug, Clone)]
pub struct Budget {
    dir: PathBuf,
    key: String,
    per_minute: u32,
}

impl Budget {
    /// A budget of `per_minute` requests in `dir`, under `key`. A rate of 0
    /// is an error: it would never admit, and there is no unlimited budget.
    /// A key that is not one plain file name is an error too.
    pub fn new(dir: PathBuf, key: String, per_minute: u32) -> Result<Self> {
        if per_minute == 0 {
            bail!("budget rate must be at least 1 request per minute");
        }
        if key.is_empty() || key.starts_with('.') || key.contains(['/', '\\', '\0']) {
            bail!("budget key {key:?} is not a plain file name");
        }
        Ok(Self { dir, key, per_minute })
    }

    /// `$XDG_CACHE_HOME/drata/budget` (else `$HOME/.cache/drata/budget`).
    /// Fails closed when neither resolves: no dir is never "no budget".
    pub fn default_dir() -> Result<PathBuf> {
        crate::config::xdg_cache_dir()
            .map(|d| d.join("drata").join("budget"))
            .ok_or_else(|| eyre!("budget dir: neither XDG_CACHE_HOME nor HOME is set"))
    }

    fn state_path(&self) -> PathBuf {
        self.dir.join(format!("{}.json", self.key))
    }

    fn lock_path(&self) -> PathBuf {
        self.dir.join(format!("{}.lock", self.key))
    }

    fn temp_path(&self) -> PathBuf {
        self.dir.join(format!("{}.json.tmp", self.key))
    }

    /// Take one token, waiting outside the lock until one refills. Every
    /// error names the file it concerns.
    pub async fn acquire(&self) -> Result<()> {
        loop {
            match self.draw().await? {
                Decision::Admit => return Ok(()),
                Decision::Wait(wait) => {
                    debug!(
                        key = %self.key,
                        per_minute = self.per_minute,
                        wait_ms = wait.as_millis() as u64,
                        "budget empty, waiting for a token"
                    );
                    sleep(wait).await;
                }
            }
        }
    }

    /// One locked read-take-write. The lock is released before returning, so
    /// the caller's wait happens outside it.
    async fn draw(&self) -> Result<Decision> {
        fs::create_dir_all(&self.dir).with_context(|| format!("budget dir {}", self.dir.display()))?;
        let lock = self.lock().await?;
        let decision = self.take_locked();
        // Closing the file would release it too; unlocking first makes the
        // release explicit and keeps a lock error from hiding a take error.
        lock.unlock().with_context(|| {
            format!(
                "budget dir {}: unlock {}",
                self.dir.display(),
                self.lock_path().display()
            )
        })?;
        decision
    }

    /// Open and lock `<key>.lock`, retrying a lock held elsewhere every
    /// `LOCK_RETRY` up to `LOCK_DEADLINE`. Any other lock error is immediate.
    async fn lock(&self) -> Result<File> {
        let path = self.lock_path();
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| format!("budget dir {}: open {}", self.dir.display(), path.display()))?;
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(TryLockError::WouldBlock) => {
                    if started.elapsed() >= LOCK_DEADLINE {
                        bail!(
                            "budget lock {} held for {}s by another drata process",
                            path.display(),
                            LOCK_DEADLINE.as_secs()
                        );
                    }
                    sleep(LOCK_RETRY).await;
                }
                Err(TryLockError::Error(e)) => {
                    return Err(e)
                        .with_context(|| format!("budget dir {}: lock {}", self.dir.display(), path.display()));
                }
            }
        }
    }

    /// Under the lock: read the state, take, and write it back on `Admit`, or
    /// on a `Wait` whose clock moved back: an unpersisted re-anchor would leave
    /// the future `at-ms` on disk, and every draw would refill nothing until
    /// the wall clock caught up.
    fn take_locked(&self) -> Result<Decision> {
        let now_ms = now_ms()?;
        let path = self.state_path();
        let mut state = read_state(&path)?.unwrap_or(State {
            tokens: f64::from(burst(self.per_minute)),
            at_ms: now_ms,
        });
        let read_at_ms = state.at_ms;
        let decision = take(&mut state, self.per_minute, now_ms);
        let re_anchored = state.at_ms < read_at_ms;
        if decision == Decision::Admit || re_anchored {
            self.write_state(&state)?;
        }
        Ok(decision)
    }

    /// Write `state` atomically: a temp file in the same dir (so the rename
    /// never crosses filesystems), fsync, rename over the state file.
    fn write_state(&self, state: &State) -> Result<()> {
        let temp = self.temp_path();
        let path = self.state_path();
        let context = || format!("budget dir {}: write {}", self.dir.display(), path.display());
        let body = serde_json::to_vec(state).with_context(context)?;
        let mut file = File::create(&temp).with_context(context)?;
        file.write_all(&body).with_context(context)?;
        file.sync_all().with_context(context)?;
        fs::rename(&temp, &path).with_context(context)?;
        Ok(())
    }
}

/// The state at `path`: `None` when the file does not exist (a full bucket),
/// an error naming the file when it does not parse or holds a negative or
/// non-finite count.
fn read_state(path: &Path) -> Result<Option<State>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("budget state {}: read", path.display())),
    };
    let state: State = serde_json::from_str(&text).map_err(|e| corrupt(path, &e.to_string()))?;
    if !state.tokens.is_finite() || state.tokens < 0.0 {
        return Err(corrupt(path, &format!("tokens is {}", state.tokens)));
    }
    Ok(Some(state))
}

fn corrupt(path: &Path, why: &str) -> eyre::Report {
    eyre!(
        "budget state {} is corrupt: {why}; delete it to reset the budget",
        path.display()
    )
}

/// Wall-clock epoch milliseconds. A clock before 1970 is an error, not 0.
fn now_ms() -> Result<u64> {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("budget: the system clock reads before 1970")?;
    Ok(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests;
