//! Minimal Chromium launch reproducer (diagnostic only, never production).
//!
//! WHY THIS EXISTS: Chromium 157 exits at startup with STATUS_BREAKPOINT
//! (0x80000003) when spawned from the `tauri dev` app process, but the same
//! executable + args + profile works from PowerShell and `cargo test`. Nine
//! `CreateProcess` flag variants all died in-app, so the differentiator must
//! be the parent context (the app sits in a Windows job object:
//! `in_job=true`) or our `CreateProcessW` usage itself.
//!
//! This binary isolates that with ONE controlled comparison: it spawns
//! Chromium the ordinary way (`std::process::Command`, exactly like an
//! Explorer/PowerShell launch — no custom flags, no hidden console, no
//! handle games) and reports alive/exit/CDP on a single stdout line.
//!
//! Run it in two contexts and compare:
//! 1. Directly from PowerShell (clean context) — expected: CDP ready.
//! 2. As a child of the app via `octavius_browser_spawn_reproducer`
//!    (inherits the app's job membership) — the verdict:
//!    - WORKS in-app  -> our `CreateProcessW` usage is the culprit, not the
//!      job. Next step: make our spawn byte-identical to this one.
//!    - FAILS in-app  -> the job/parent context is the culprit, our API
//!      usage is exonerated. Next step: who creates the job and how to
//!      launch outside it.
//!
//! Usage:
//!   chrome_launch_probe --exe PATH --profile DIR --port N [--stdio null|inherit] [--wait-secs N]
//!
//! std-only (no third-party deps) so it stays a faithful minimal launcher.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn usage() -> ! {
    eprintln!("usage: chrome_launch_probe --exe PATH --profile DIR --port N [--stdio null|inherit] [--wait-secs N]");
    std::process::exit(2);
}

fn cdp_ready(port: u16) -> bool {
    let addr = format!("127.0.0.1:{port}");
    let socket_addr: std::net::SocketAddr = match addr.parse() {
        Ok(a) => a,
        Err(_) => return false,
    };
    let mut stream = match TcpStream::connect_timeout(&socket_addr, Duration::from_millis(800)) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let req = format!("GET /json/version HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut buf = [0u8; 4096];
    let mut head = Vec::new();
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                head.extend_from_slice(&buf[..n]);
                if head.windows(4).any(|w| w == b"\r\n\r\n") || head.len() > 8192 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&head);
    text.lines().next().map(|l| l.contains(" 200 ")).unwrap_or(false)
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let mut exe: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut stdio = "null".to_string();
    let mut wait_secs = 15u64;
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--exe" => {
                i += 1;
                exe = argv.get(i).cloned();
            }
            "--profile" => {
                i += 1;
                profile = argv.get(i).cloned();
            }
            "--port" => {
                i += 1;
                port = argv.get(i).and_then(|s| s.parse().ok());
            }
            "--stdio" => {
                i += 1;
                stdio = argv.get(i).cloned().unwrap_or_default();
            }
            "--wait-secs" => {
                i += 1;
                wait_secs = argv.get(i).and_then(|s| s.parse().ok()).unwrap_or(15);
            }
            _ => usage(),
        }
        i += 1;
    }
    let (exe, profile, port) = match (exe, profile, port) {
        (Some(e), Some(p), Some(pt)) => (e, p, pt),
        _ => usage(),
    };
    if stdio != "null" && stdio != "inherit" {
        usage();
    }
    let _ = std::fs::create_dir_all(&profile);

    let null_stdio = stdio == "null";
    let child_desc = if null_stdio { "null" } else { "inherit" };
    let mut cmd = Command::new(&exe);
    cmd.arg(format!("--user-data-dir={profile}"))
        .arg(format!("--remote-debugging-port={port}"))
        .arg("--remote-debugging-address=127.0.0.1")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-sync")
        .arg("--disable-search-engine-choice-screen")
        .arg("--disable-features=TranslateUI")
        .stdin(Stdio::null());
    if null_stdio {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            println!("PROBE_RESULT spawn_failed=true error={e} stdio={child_desc}");
            return;
        }
    };
    // try_clone for stdout/stderr separately: stdout takes ownership above;
    // stderr gets its own handle. (If clone fails we already fell back.)
    let pid = child.id();
    let deadline = Instant::now() + Duration::from_secs(wait_secs);
    let mut ready = false;
    while Instant::now() < deadline {
        if cdp_ready(port) {
            ready = true;
            break;
        }
        // Early exit: no point waiting out the clock for a dead process.
        match child.try_wait() {
            Ok(Some(_)) => break,
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    std::thread::sleep(Duration::from_millis(300));
    let (alive, exit) = match child.try_wait() {
        Ok(None) => (true, "<running>".to_string()),
        Ok(Some(s)) => (false, s.code().map(|c| c.to_string()).unwrap_or("<none>".to_string())),
        Err(e) => (false, format!("<wait-error: {e}>")),
    };
    let _ = child.kill();
    let _ = child.wait();
    println!("PROBE_RESULT spawn_failed=false pid={pid} port={port} stdio={child_desc} alive={alive} exit={exit} cdp_ready={ready}");
}
