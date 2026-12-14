#![allow(dead_code)] // each test crate that mounts this uses a subset
//! A raw-socket HTTP/1.1 server for responses wiremock cannot send: hyper
//! refuses a `Content-Length` that disagrees with the body, so a truncated
//! transfer needs bytes written by hand. Each connection reads one request,
//! writes the bytes `answer` returns for its method and path, and closes.

use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// `answer(method, path_and_query)` returns the full raw response bytes.
pub type Answer = Arc<dyn Fn(&str, &str) -> Vec<u8> + Send + Sync>;

/// A 200 JSON response whose `Content-Length` claims `claimed` bytes but whose
/// body is `sent`: the connection closes short.
pub fn truncated(claimed: usize, sent: &str) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {claimed}\r\nConnection: close\r\n\r\n{sent}")
        .into_bytes()
}

/// A complete response with `status` and a JSON `body`.
pub fn complete(status: u16, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// Start the server; returns its base URL. It serves until the test ends.
pub async fn start(answer: Answer) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let answer = answer.clone();
            tokio::spawn(async move {
                let Some((method, target)) = read_request(&mut sock).await else {
                    return;
                };
                let bytes = answer(&method, &target);
                let _ = sock.write_all(&bytes).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    format!("http://{addr}")
}

/// Read one request (head and a `Content-Length` body); returns its method
/// and request target.
async fn read_request(sock: &mut tokio::net::TcpStream) -> Option<(String, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        let n = sock.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let length = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse::<usize>().ok())?
        })
        .unwrap_or(0);
    while buf.len() < head_end + length {
        let n = sock.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let mut first = head.lines().next()?.split_whitespace();
    Some((first.next()?.to_string(), first.next()?.to_string()))
}
