//! Cold-start smoke test: the regression test for "the app doesn't open".
//!
//! Launches the real `octavius-tauri-shell` binary as a child process and
//! asserts staged startup reaches `window-shown` within a bounded timeout,
//! reading the same per-process probe log the watchdog uses. Any stage that
//! stops arriving fails the test with the log tail attached — never silence.
//!
//! The binary needs no frontend for this: window/WebView creation is
//! independent of what the dev server serves. Web content and IPC readiness
//! are covered by the bridge contract tests and `octavius_ping`, not here.
//!
//! Set `OCTAVIUS_SKIP_SMOKE=1` to skip (e.g. headless Linux CI without a
//! window station). The test kills its child in all outcomes.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const STAGE_TIMEOUT: Duration = Duration::from_secs(90);
const POLL_STEP: Duration = Duration::from_millis(500);

/// Kills the child on drop so a failed assertion never leaks a GUI process.
struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn probe_logs_now() -> HashSet<PathBuf> {
    std::fs::read_dir(std::env::temp_dir())
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|entry| entry.path()))
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("octavius-startup-") && n.ends_with(".log"))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn read_log(path: &PathBuf) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn cold_start_reaches_window_shown() {
    if !cfg!(target_os = "windows") {
        eprintln!("SKIP cold_start_reaches_window_shown: Windows-only smoke test");
        return;
    }
    if std::env::var("OCTAVIUS_SKIP_SMOKE").is_ok() {
        eprintln!("SKIP cold_start_reaches_window_shown: OCTAVIUS_SKIP_SMOKE set");
        return;
    }

    let before = probe_logs_now();
    let exe = env!("CARGO_BIN_EXE_octavius-tauri-shell");
    let mut child = ChildGuard(Some(
        Command::new(exe)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn smoke-test child"),
    ));
    let pid = child.0.as_ref().expect("child present").id();

    // The binary names its probe log by pid; wait for the file to appear.
    let deadline = Instant::now() + STAGE_TIMEOUT;
    let log_path = loop {
        if Instant::now() >= deadline {
            panic!("smoke child produced no probe log within {STAGE_TIMEOUT:?}");
        }
        let fresh: Vec<PathBuf> = probe_logs_now().difference(&before).cloned().collect();
        if let Some(path) = fresh.into_iter().next() {
            break path;
        }
        if let Ok(Some(_)) = child.0.as_mut().expect("child present").try_wait() {
            panic!("smoke child exited before writing its probe log");
        }
        std::thread::sleep(POLL_STEP);
    };

    // Drive to window-shown; an early exit is a failure with the log attached.
    let deadline = Instant::now() + STAGE_TIMEOUT;
    loop {
        if Instant::now() >= deadline {
            panic!(
                "cold start never reached window-shown within {STAGE_TIMEOUT:?}\nlog tail:\n{}",
                tail(&read_log(&log_path))
            );
        }
        let body = read_log(&log_path);
        if body.contains("stage=window-shown") {
            assert!(
                !body.contains("watchdog-timeout"),
                "watchdog fired during smoke run:\n{}",
                tail(&body)
            );
            eprintln!(
                "smoke cold start ok (pid {pid}, log {})",
                log_path.display()
            );
            return;
        }
        match child.0.as_mut().expect("child present").try_wait() {
            Ok(Some(status)) => panic!(
                "smoke child exited early with {status} before window-shown\nlog tail:\n{}",
                tail(&body)
            ),
            Ok(None) => {}
            Err(e) => panic!("try_wait failed: {e}"),
        }
        std::thread::sleep(POLL_STEP);
    }
}

fn tail(body: &str) -> String {
    body.lines()
        .rev()
        .take(15)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n")
}
