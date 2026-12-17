//! `--no-retry-429` / `DRATA_NO_RETRY_429` at the process level: a 429 fails
//! at once with the server's `Retry-After` named, and a malformed env value is
//! a usage error (exit 2) before anything is sent. And the host-wide request
//! budget the binary attaches to every client it builds: shared across
//! processes, fail-closed on an unusable cache dir, and a rate of 1 to 490
//! (Drata's per-IP limit of 500, less the burst).

use std::process::{Command, Output};
use std::time::{Duration, Instant};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

/// Run the built binary with `argv` against `server`, with `envs` added, a
/// Drata key from the environment and an empty config home.
async fn run_binary(server: &MockServer, argv: &[&str], envs: &[(&str, &str)]) -> Output {
    let scratch = tempfile::tempdir().expect("tempdir");
    run_binary_in(scratch.path(), server, argv, envs).await
}

/// `run_binary` with `home` as the config, data and cache home, so a test can
/// read what the run left there.
async fn run_binary_in(home: &std::path::Path, server: &MockServer, argv: &[&str], envs: &[(&str, &str)]) -> Output {
    let uri = server.uri();
    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    let envs: Vec<(String, String)> = envs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    tokio::task::spawn_blocking({
        let dir = home.to_path_buf();
        move || {
            Command::new(env!("CARGO_BIN_EXE_drata"))
                .args(&argv)
                .env("DRATA_TEST_BASE_URL", uri)
                .env("DRATA_API_KEY", "drata-test-key")
                .env_remove("DRATA_PROFILE")
                .env_remove("DRATA_NO_RETRY_429")
                .env_remove("DRATA_REQUESTS_PER_MINUTE")
                .env("XDG_CONFIG_HOME", &dir)
                .env("XDG_DATA_HOME", &dir)
                .env("XDG_CACHE_HOME", &dir)
                .envs(envs)
                .output()
                .expect("run drata")
        }
    })
    .await
    .expect("join")
}

#[tokio::test]
async fn no_retry_429_env_fails_fast() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "120")
                .set_body_json(serde_json::json!({"message": "slow down"})),
        )
        .mount(&server)
        .await;

    let started = std::time::Instant::now();
    let out = run_binary(&server, &["user", "list"], &[("DRATA_NO_RETRY_429", "1")]).await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Retry-After: 120s"), "{stderr}");
    assert!(!stderr.contains("drata: rate limited, waiting"), "{stderr}");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn no_retry_429_flag_fails_fast() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "120"))
        .mount(&server)
        .await;

    let out = run_binary(&server, &["--no-retry-429", "user", "list"], &[]).await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Retry-After: 120s"), "{stderr}");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn bad_no_retry_429_env_exits_2() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["user", "list"], &[("DRATA_NO_RETRY_429", "maybe")]).await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("DRATA_NO_RETRY_429"), "{stderr}");
    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn run_attaches_the_budget() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [],
            "pagination": {"cursor": null}
        })))
        .mount(&server)
        .await;
    let home = tempfile::tempdir().expect("tempdir");

    let out = run_binary_in(home.path(), &server, &["--region", "EU", "user", "list"], &[]).await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let budget = home.path().join("drata").join("budget");
    let mut names: Vec<String> = std::fs::read_dir(&budget)
        .unwrap_or_else(|e| panic!("no budget dir {}: {e}", budget.display()))
        .map(|entry| entry.expect("dir entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["drata-eu.json", "drata-eu.lock"],
        "one lowercased bucket, no temp file"
    );
}

/// Pages of a cursor list: the page after cursor `n` is `n + 1`, each with one
/// item, and page `PAGES` ends the list with a null cursor.
struct CursorPages;

const PAGES: u32 = 8;

impl Respond for CursorPages {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let page: u32 = req
            .url
            .query_pairs()
            .find(|(k, _)| k == "cursor")
            .map(|(_, v)| v.parse().expect("numeric cursor"))
            .unwrap_or(1);
        let next = (page < PAGES).then(|| (page + 1).to_string());
        ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{"id": page}],
            "pagination": {"cursor": next}
        }))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_processes_share_one_budget() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(CursorPages)
        .mount(&server)
        .await;
    let home = tempfile::tempdir().expect("tempdir");
    let argv = ["--requests-per-minute", "60", "user", "list"];

    let started = Instant::now();
    let (a, b) = tokio::join!(
        run_binary_in(home.path(), &server, &argv, &[]),
        run_binary_in(home.path(), &server, &argv, &[]),
    );
    let elapsed = started.elapsed();

    for out in [&a, &b] {
        assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    }
    assert_eq!(server.received_requests().await.unwrap().len(), 2 * PAGES as usize);
    // 16 requests on one bucket of 10 at 60/min: the last 6 wait 1s each.
    assert!(
        elapsed >= Duration::from_millis(5500),
        "16 requests at 60/min with a burst of 10 took {elapsed:?}, under 5.5s"
    );
}

#[tokio::test]
async fn unwritable_cache_fails_closed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(CursorPages)
        .mount(&server)
        .await;
    let home = tempfile::tempdir().expect("tempdir");
    let cache = home.path().join("cache");
    std::fs::create_dir(&cache).expect("cache dir");
    // A regular file where the budget's parent dir must go: create_dir_all
    // fails on it whoever runs the test, root included.
    let blocker = cache.join("drata");
    std::fs::write(&blocker, "not a dir").expect("blocker file");

    let out = run_binary_in(
        home.path(),
        &server,
        &["user", "list"],
        &[("XDG_CACHE_HOME", cache.to_str().expect("utf-8 path"))],
    )
    .await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&blocker.display().to_string()), "{stderr}");
    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn bad_rate_exits_2() {
    let server = MockServer::start().await;

    let flag = run_binary(&server, &["--requests-per-minute", "501", "user", "list"], &[]).await;
    let flag_err = String::from_utf8_lossy(&flag.stderr);
    assert_eq!(flag.status.code(), Some(2), "{flag_err}");
    assert!(flag_err.contains("--requests-per-minute"), "{flag_err}");

    let env = run_binary(&server, &["user", "list"], &[("DRATA_REQUESTS_PER_MINUTE", "0")]).await;
    let env_err = String::from_utf8_lossy(&env.stderr);
    assert_eq!(env.status.code(), Some(2), "{env_err}");
    assert!(env_err.contains("DRATA_REQUESTS_PER_MINUTE"), "{env_err}");

    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn the_rate_maximum_is_490() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [],
            "pagination": {"cursor": null}
        })))
        .mount(&server)
        .await;

    let flag = run_binary(&server, &["--requests-per-minute", "491", "user", "list"], &[]).await;
    let flag_err = String::from_utf8_lossy(&flag.stderr);
    assert_eq!(flag.status.code(), Some(2), "{flag_err}");
    let env = run_binary(&server, &["user", "list"], &[("DRATA_REQUESTS_PER_MINUTE", "491")]).await;
    let env_err = String::from_utf8_lossy(&env.stderr);
    assert_eq!(env.status.code(), Some(2), "{env_err}");
    assert_eq!(server.received_requests().await.unwrap().len(), 0);

    let flag = run_binary(&server, &["--requests-per-minute", "490", "user", "list"], &[]).await;
    assert_eq!(flag.status.code(), Some(0), "{}", String::from_utf8_lossy(&flag.stderr));
    let env = run_binary(&server, &["user", "list"], &[("DRATA_REQUESTS_PER_MINUTE", "490")]).await;
    assert_eq!(env.status.code(), Some(0), "{}", String::from_utf8_lossy(&env.stderr));
}
