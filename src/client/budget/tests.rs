#![allow(clippy::unwrap_used)]
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const T0: u64 = 1_797_480_000_000;

fn full(per_minute: u32) -> State {
    State {
        tokens: f64::from(burst(per_minute)),
        at_ms: T0,
    }
}

fn admits(state: &mut State, per_minute: u32, now_ms: u64) -> usize {
    let mut n = 0;
    while take(state, per_minute, now_ms) == Decision::Admit {
        n += 1;
        assert!(n <= 1_000, "the bucket never ran dry");
    }
    n
}

#[test]
fn a_full_bucket_admits_the_burst_then_waits() {
    let mut state = full(250);
    assert_eq!(admits(&mut state, 250, T0), 10);
    // One token at 250/min refills in 240ms.
    assert_eq!(take(&mut state, 250, T0), Decision::Wait(Duration::from_millis(240)));
}

#[test]
fn refill_after_60s_caps_at_the_burst() {
    let mut state = full(250);
    admits(&mut state, 250, T0);
    // 60s at 250/min is 250 tokens; the bucket holds 10.
    assert_eq!(admits(&mut state, 250, T0 + 60_000), 10);
}

#[test]
fn a_partial_refill_admits_only_whole_tokens() {
    let mut state = full(60);
    admits(&mut state, 60, T0);
    // 1.5s at 60/min is 1.5 tokens: one admit, then half a token to wait for.
    assert_eq!(admits(&mut state, 60, T0 + 1_500), 1);
    assert_eq!(
        take(&mut state, 60, T0 + 1_500),
        Decision::Wait(Duration::from_millis(500))
    );
}

#[test]
fn a_clock_moved_back_refills_nothing_and_re_anchors() {
    let mut state = full(250);
    admits(&mut state, 250, T0);
    let earlier = T0 - 5_000;
    match take(&mut state, 250, earlier) {
        Decision::Wait(wait) => assert!(wait <= Duration::from_millis(240), "waited {wait:?}"),
        Decision::Admit => panic!("a clock moved back refilled the bucket"),
    }
    assert_eq!(state.at_ms, earlier, "the bucket re-anchors at the earlier clock");
    // Refill resumes from the new anchor at once, not when the clock catches up.
    assert_eq!(take(&mut state, 250, earlier + 240), Decision::Admit);
}

#[test]
fn a_rate_of_5_per_minute_has_a_burst_of_5() {
    let mut state = full(5);
    assert_eq!(state.tokens, 5.0);
    assert_eq!(admits(&mut state, 5, T0), 5);
    assert_eq!(take(&mut state, 5, T0), Decision::Wait(Duration::from_secs(12)));
}

#[test]
fn a_wait_is_never_zero() {
    let mut state = State {
        tokens: 1.0 - 1e-12,
        at_ms: T0,
    };
    assert_eq!(take(&mut state, 500, T0), Decision::Wait(Duration::from_millis(1)));
}

#[test]
fn key_lowercases_the_region_and_names_safebase() {
    assert_eq!(key(Backend::Drata, Some("EU")), "drata-eu");
    assert_eq!(key(Backend::Drata, Some("apac")), "drata-apac");
    assert_eq!(key(Backend::Drata, None), "drata-us");
    assert_eq!(key(Backend::Safebase, None), "safebase");
}

#[test]
fn new_rejects_a_zero_rate_and_a_path_key() {
    let dir = tempfile::tempdir().unwrap();
    let zero = Budget::new(dir.path().to_path_buf(), "drata-us".into(), 0).unwrap_err();
    assert!(zero.to_string().contains("at least 1"), "{zero}");
    let escape = Budget::new(dir.path().to_path_buf(), "../drata-us".into(), 250).unwrap_err();
    assert!(escape.to_string().contains("plain file name"), "{escape}");
    assert!(Budget::new(dir.path().to_path_buf(), "drata-us".into(), 250).is_ok());
}

#[tokio::test]
async fn acquire_creates_the_dir_and_writes_the_state() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("drata").join("budget");
    let budget = Budget::new(dir.clone(), "drata-us".into(), 250).unwrap();
    assert!(!dir.exists(), "nothing touches the disk before the first acquire");

    budget.acquire().await.unwrap();

    let state: State = serde_json::from_str(&fs::read_to_string(dir.join("drata-us.json")).unwrap()).unwrap();
    assert_eq!(state.tokens, 9.0);
    assert!(dir.join("drata-us.lock").exists());
    assert!(!dir.join("drata-us.json.tmp").exists(), "the temp file is renamed away");
}

#[tokio::test]
async fn corrupt_state_is_an_error_not_unlimited() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("drata-us.json");
    fs::write(&path, "garbage").unwrap();
    let budget = Budget::new(dir.path().to_path_buf(), "drata-us".into(), 250).unwrap();

    let err = budget.acquire().await.unwrap_err().to_string();

    assert!(err.contains(&path.display().to_string()), "{err}");
    assert!(err.contains("is corrupt"), "{err}");
    assert!(err.contains("delete it to reset the budget"), "{err}");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "garbage",
        "the file is left as found"
    );
}

#[tokio::test]
async fn negative_tokens_are_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("drata-us.json");
    let body = r#"{"tokens": -1.0, "at-ms": 1797480000000}"#;
    fs::write(&path, body).unwrap();
    let budget = Budget::new(dir.path().to_path_buf(), "drata-us".into(), 250).unwrap();

    let err = budget.acquire().await.unwrap_err().to_string();

    assert!(err.contains("tokens is -1"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), body);
}

#[tokio::test]
async fn two_budgets_on_one_dir_share_the_bucket() {
    let dir = tempfile::tempdir().unwrap();
    // 10/min: after the burst of 10, the next token is 6s away. At 60/min it was 1s away, and acquire's
    // blocking fsync on a slow CI runner delayed the 500ms sleep past that, admitting an 11th.
    let first = Budget::new(dir.path().to_path_buf(), "drata-us".into(), 10).unwrap();
    let second = Budget::new(dir.path().to_path_buf(), "drata-us".into(), 10).unwrap();
    let admitted = Arc::new(AtomicUsize::new(0));

    let draw = |budget: Budget, admitted: Arc<AtomicUsize>| async move {
        for _ in 0..10 {
            budget.acquire().await.unwrap();
            admitted.fetch_add(1, Ordering::SeqCst);
        }
    };
    let tasks = [
        tokio::spawn(draw(first, admitted.clone())),
        tokio::spawn(draw(second, admitted.clone())),
    ];
    sleep(Duration::from_millis(500)).await;
    let count = admitted.load(Ordering::SeqCst);
    for task in tasks {
        task.abort();
    }

    assert_eq!(count, 10, "two budgets on one dir admit one burst between them");
}

#[tokio::test]
async fn a_held_lock_is_waited_for_not_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let budget = Budget::new(dir.path().to_path_buf(), "drata-us".into(), 250).unwrap();
    let holder = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.path().join("drata-us.lock"))
        .unwrap();
    holder.try_lock().unwrap();

    let waiter = tokio::spawn(async move { budget.acquire().await });
    sleep(Duration::from_millis(200)).await;
    assert!(!waiter.is_finished(), "acquire went ahead under another holder's lock");

    holder.unlock().unwrap();
    tokio::time::timeout(Duration::from_secs(2), waiter)
        .await
        .expect("acquire finished once the lock was released")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn a_future_clock_on_disk_re_anchors_and_admits_within_a_token_interval() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("drata-us.json");
    // 2100-01-01: the wall clock moved back past this bucket's last refill.
    fs::write(&path, r#"{"tokens": 0.0, "at-ms": 4102444800000}"#).unwrap();
    // 250/min refills one token every 240ms.
    let budget = Budget::new(dir.path().to_path_buf(), "drata-us".into(), 250).unwrap();

    let started = Instant::now();
    tokio::time::timeout(Duration::from_secs(2), budget.acquire())
        .await
        .expect("a future at-ms on disk stalled acquire")
        .unwrap();
    let elapsed = started.elapsed();

    assert!(elapsed < Duration::from_secs(1), "admitted after {elapsed:?}");
    let state: State = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert!(
        state.at_ms <= now_ms().unwrap(),
        "the state file kept a future at-ms: {}",
        state.at_ms
    );
}
