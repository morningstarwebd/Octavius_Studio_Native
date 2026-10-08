//! Browser-runtime smoke test: the regression test for
//! `BROWSER_HOST_ENV_FAILED: no browser runtime found`.
//!
//! Layer 2 of the cutover acceptance (§42): launch the real Chromium host,
//! confirm the CDP `/json/version` endpoint answers, and confirm the runtime
//! is pinned and complete. This is the first check to run after populating
//! `browser-runtime/` — it validates the exact path the manual-open command
//! uses, without needing the full Tauri app.
//!
//! Opt in with `OCTAVIUS_BROWSER_SMOKE=1` so machines without the runtime
//! (or CI) skip instead of failing.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

fn runtime_file(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("browser-runtime")
        .join(name)
}

/// Kills the child on drop so a failed assertion never leaks a browser.
struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[test]
fn browser_runtime_is_pinned_and_complete() {
    if std::env::var("OCTAVIUS_BROWSER_SMOKE").ok().as_deref() != Some("1") {
        eprintln!("set OCTAVIUS_BROWSER_SMOKE=1 to run");
        return;
    }

    // Manifest must exist and be pinned (no REPLACE_ME placeholders).
    let manifest =
        std::fs::read_to_string(runtime_file("manifest.json")).expect("manifest.json must exist");
    assert!(
        !manifest.contains("REPLACE_ME"),
        "manifest.json still contains REPLACE_ME placeholders"
    );
    assert!(manifest.contains("\"chrome.exe\""));

    // Every required file must be present.
    for required in [
        "chrome.exe",
        "chrome_elf.dll",
        "chrome.dll",
        "resources.pak",
        "icudtl.dat",
        "v8_context_snapshot.bin",
    ] {
        assert!(
            runtime_file(required).exists(),
            "browser-runtime is missing required file: {required}"
        );
    }
}

#[test]
#[ignore = "spawns a real (headless) browser; run explicitly with --ignored"]
fn smoke_chromium_serves_cdp() {
    if std::env::var("OCTAVIUS_BROWSER_SMOKE").ok().as_deref() != Some("1") {
        eprintln!("set OCTAVIUS_BROWSER_SMOKE=1 to run");
        return;
    }

    // Bind an ephemeral port first so two runs never collide.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let profile = std::env::temp_dir().join(format!("octavius-smoke-profile-{port}"));
    std::fs::create_dir_all(&profile).expect("profile dir");

    let child = Command::new(runtime_file("chrome.exe"))
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("--remote-debugging-port={port}"))
        .arg("--remote-debugging-address=127.0.0.1")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--headless=new")
        .spawn()
        .expect("spawn chrome.exe");
    let mut guard = ChildGuard(Some(child));

    // Poll /json/version until it answers or the deadline passes.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut answered = false;
    let mut body = String::new();
    while Instant::now() < deadline {
        if let Ok(response) = http_get(&format!("http://127.0.0.1:{port}/json/version")) {
            body = response;
            answered = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    drop(guard);

    assert!(
        answered,
        "Chromium did not open the CDP port within 30s; last body was: {body}"
    );
    assert!(
        body.contains("Chrome") || body.contains("Chromium"),
        "unexpected /json/version body: {body}"
    );
}

/// Minimal HTTP/1.0 GET without adding a dependency to the test target.
fn http_get(url: &str) -> Result<String, String> {
    let authority = url.trim_start_matches("http://");
    let (host, path) = match authority.split_once('/') {
        Some((h, p)) => (h, format!("/{}", p)),
        None => (authority, "/".to_string()),
    };
    let mut stream =
        TcpStream::connect(host).map_err(|e| format!("connect {host}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .ok();
    // Chrome's DevTools HTTP server rejects HTTP/1.0 (empty reply) and does
    // not honor `Connection: close`, so send a plain HTTP/1.1 request and
    // read until the 3s read timeout ends the response.
    let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("write: {e}"))?;
    let mut response = Vec::new();
    match stream.read_to_end(&mut response) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
            || e.kind() == std::io::ErrorKind::TimedOut => {}
        Err(e) => return Err(format!("read: {e}")),
    }
    let response = String::from_utf8_lossy(&response).to_string();
    response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .ok_or_else(|| format!("malformed HTTP response: {response}"))
}
