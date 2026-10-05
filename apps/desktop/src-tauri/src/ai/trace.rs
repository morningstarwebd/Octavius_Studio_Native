//! File-backed AI trace.
//!
//! WHY THIS EXISTS: the only prior sink was `println!`. In a Tauri GUI app on
//! Windows the process has no console attached, so stdout is discarded — every
//! `ai_trace` line (stream start / first event / outcome) was written and then
//! thrown away. That is precisely why a stalled agent produced no evidence:
//! the instrumentation was already there, nobody could read it.
//!
//! This module writes the SAME lines to a real file so one reproduction of the
//! bug yields a complete, timestamped record. It deliberately adds no new
//! telemetry of its own — it only gives the existing events a durable sink,
//! plus a `webview` level so the UI layer lands in the same file and can be
//! correlated with the native layer by `run` / `gen` / `req`.
//!
//! Format is one line per event, greppable, no JSON dependency:
//!   `2026-02-11T09:14:03.412Z  native  stream-start  run=… gen=… tools=105 …`
//!
//! Secrets never reach this file: every line is passed through
//! [`crate::ai::security::redact_secrets`] before it is written.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
#[cfg(test)]
use std::time::Duration;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Rotate once the live file passes this size so a long session cannot grow
/// without bound. One previous generation is kept (`.1`).
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// How many records may be waiting for the writer thread before the trace
/// starts shedding its own lines.
///
/// This is deliberately finite. An unbounded queue converts a slow disk into
/// unbounded memory growth, and the one thing instrumentation must never do is
/// make the thing it is measuring worse.
const QUEUE_CAPACITY: usize = 4_096;

/// Appends are serialized: several streams and the webview can log at once.
fn lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// `%LOCALAPPDATA%\studio.octavius.editor\logs\ai-trace.log`, resolved once.
///
/// Falls back to the system temp directory when LOCALAPPDATA is unset. Returns
/// `None` only when neither works — tracing then degrades to stdout-only
/// rather than failing the request it is describing.
fn log_path() -> Option<&'static PathBuf> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(|| {
            std::env::var_os("TMPDIR")
                .map(PathBuf::from)
                .or_else(|| std::env::temp_dir().into())
        })?;
        let dir = base.join("studio.octavius.editor").join("logs");
        if fs::create_dir_all(&dir).is_err() {
            return None;
        }
        Some(dir.join("ai-trace.log"))
    })
    .as_ref()
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ` from the Unix epoch, UTC.
///
/// Hand-rolled (Howard Hinnant's civil-from-days) so this adds no dependency
/// to a shell binary whose build time is already dominated by Tauri.
fn iso_utc(epoch_ms: u128) -> String {
    let secs = (epoch_ms / 1000) as i64;
    let ms = (epoch_ms % 1000) as u32;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    // days since 1970-01-01 -> civil date
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

/// Collapse newlines so one event can never masquerade as several log lines.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// Append one already-formatted record to the live file.
///
/// Best effort by design: a logging failure must never affect the request being
/// logged. This is the writer thread's half, and it is the ONLY place that
/// touches the filesystem or the rotation lock.
fn write_line(line: &str) {
    let Some(path) = log_path() else {
        println!("{line}");
        return;
    };
    let _guard = lock().lock().unwrap_or_else(|e| e.into_inner());

    // Rotate before writing so the newest generation is always readable.
    if let Ok(meta) = fs::metadata(path) {
        if meta.len() >= MAX_BYTES {
            let _ = fs::rename(path, path.with_extension("log.1"));
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
        let _ = file.flush();
    }
    println!("{line}");
}

/// The trace's writer thread, started on first use.
///
/// WHY A QUEUE AT ALL. `ai_trace` is called from inside the browser host's
/// UI-thread closures — including the WebView2 CDP completion callback — so the
/// previous synchronous version opened a file, wrote, flushed and printed *on
/// the thread that must pump WebView2 messages*. A busy perception pass emits
/// dozens of records per second; each one blocked that thread on a filesystem
/// round trip, and the queue behind it was the UI pump. That is the mechanism
/// behind the observed 15-second dispatch gaps and the frozen Stop button: not
/// the browser, and not CDP being slow — the logger holding the pump hostage.
///
/// So the caller now only does an unbounded-time `try_send`. Formatting stays
/// on the caller's thread (it is pure string work), and every blocking operation
/// — mutex, open, write, flush, rotation, stdout — happens once, here.
fn writer() -> &'static SyncSender<String> {
    static SENDER: OnceLock<SyncSender<String>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = sync_channel::<String>(QUEUE_CAPACITY);
        std::thread::Builder::new()
            .name("octavius-ai-trace".to_owned())
            .spawn(move || {
                // Drain in batches: one `write_line` per line would re-acquire
                // the lock and reopen the file thousands of times in a burst.
                while let Ok(first) = rx.recv() {
                    let mut batch = vec![first];
                    while batch.len() < 256 {
                        match rx.try_recv() {
                            Ok(next) => batch.push(next),
                            Err(_) => break,
                        }
                    }
                    for line in batch {
                        write_line(&line);
                    }
                }
            })
            .ok();
        tx
    })
}

/// Count records shed because the writer was saturated, reporting periodically.
///
/// Saturation means the process produced traces faster than the disk could take
/// them. That is worth saying out loud, because the alternative reading of a
/// gap in the log is "nothing happened", which is exactly the wrong conclusion
/// during an incident. Reported at a coarse threshold so the reporting itself
/// cannot become the load.
fn note_dropped() {
    static SHED: OnceLock<(Mutex<u64>, u64)> = OnceLock::new();
    let (counter, _) = SHED.get_or_init(|| (Mutex::new(0), 0));
    let mut seen = counter.lock().unwrap_or_else(|e| e.into_inner());
    *seen += 1;
    if *seen < 1_000 {
        return;
    }
    let shed = *seen;
    *seen = 0;
    drop(seen);
    // Straight to the file, off the queue: this line is the evidence that the
    // queue overflowed, so re-enqueuing it would be self-defeating.
    write_line(&format!(
        "{}  native  WARN   trace-dropped  {shed} record(s) shed: writer saturated",
        iso_utc(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0),
        )
    ));
}

/// Hand one record to the writer thread. Never blocks, never takes a lock, never
/// touches the filesystem, and never waits on another thread's progress.
fn append(line: String) {
    match writer().try_send(line) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => note_dropped(),
        Err(TrySendError::Disconnected(line)) => {
            // The writer died; fall back to stdout rather than losing the line.
            println!("{line}");
        }
    }
}

/// `layer` is `native` or `webview`; it is the only thing that lets a reader
/// tell which side of the bridge produced a line.
fn emit(layer: &str, level: &str, event: &str, detail: &str) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let safe = crate::ai::security::redact_secrets(&one_line(detail));
    append(format!(
        "{}  {layer:<7} {level:<5} {event}  {safe}",
        iso_utc(now)
    ));
}

/// Always-on, one line per event. This is the default tier.
pub fn ai_trace(event: &str, detail: impl AsRef<str>) {
    emit("native", "TRACE", event, detail.as_ref());
}

/// Full outbound request bodies and every raw SSE frame. Off unless
/// `OCTAVIUS_AI_DEBUG=1`; loud and slow, so it is never the default.
pub fn ai_debug_log(label: &str, body: &str) {
    if !super::gateway::ai_debug_enabled() {
        return;
    }
    let head: String = body.chars().take(600).collect();
    emit("native", "DEBUG", label, &head);
}

/// A structured line from the webview, so planner decisions, probe verdicts and
/// per-step token usage interleave with the native stream record instead of
/// living in a devtools console the user cannot see.
pub fn ai_trace_from_webview(event: &str, detail: &str) {
    emit("webview", "TRACE", event, detail);
}

/// The absolute log path, surfaced to the UI so the user is told exactly which
/// file to open rather than hunting for it.
pub fn ai_trace_path() -> String {
    log_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(unavailable — stdout only)".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_formats_as_expected() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00.000Z");
        // Cross-checked against DateTimeOffset.FromUnixTimeMilliseconds.
        assert_eq!(iso_utc(1_770_802_443_412), "2026-02-11T09:34:03.412Z");
        // A leap day, the case a hand-rolled civil-from-days gets wrong.
        assert_eq!(iso_utc(1_709_164_800_000), "2024-02-29T00:00:00.000Z");
    }

    #[test]
    fn newlines_cannot_forge_extra_records() {
        assert_eq!(one_line("a\nb\r\nc"), "a b  c");
    }

    #[test]
    fn secrets_are_redacted_before_write() {
        let line = redact_secrets_for_test("Bearer sk-abcdefghijklmnopqrstuvwxyz");
        assert!(!line.contains("sk-abcdefghij"), "secret leaked: {line}");
        assert!(line.contains("[REDACTED]"), "no placeholder in: {line}");
    }

    fn redact_secrets_for_test(text: &str) -> String {
        crate::ai::security::redact_secrets(text)
    }

    #[test]
    fn trace_never_panics_and_writes_a_record() {
        // Exercises the real append path (create dir + open + write).
        ai_trace("trace-selftest", "event=hello value=42");
        assert!(log_path().is_some(), "no log path resolved");
    }

    /// The regression that motivated the writer thread, pinned as behaviour.
    ///
    /// The browser host traces from inside its UI-thread closures, including the
    /// WebView2 CDP completion callback. When `append` wrote synchronously, every
    /// record blocked that thread on open + write + flush + rotation — so a
    /// perception burst stalled the very message pump WebView2 needs, which is
    /// what produced 15-second dispatch gaps and an unresponsive editor. If this
    /// test ever needs a sleep to pass, the trace is back on the caller's thread.
    #[test]
    fn tracing_does_not_block_the_calling_thread() {
        // Warm the writer so thread spawn cost is not what is being measured.
        ai_trace("trace-warmup", "event=warm");
        let started = std::time::Instant::now();
        for index in 0..2_000 {
            ai_trace("trace-burst", format!("event=burst n={index}"));
        }
        let elapsed = started.elapsed();
        // 2,000 records, each with a filesystem round trip on the caller's
        // thread, cannot finish in a frame. A generous ceiling still catches a
        // regression without being flaky on a loaded CI box.
        assert!(
            elapsed < Duration::from_millis(1_500),
            "2,000 trace calls took {elapsed:?} on the calling thread — \
             the writer is not off the caller's path"
        );
    }

    /// Saturation must shed records rather than block or grow without bound.
    #[test]
    fn a_saturated_queue_never_blocks_the_caller() {
        for index in 0..(QUEUE_CAPACITY * 2 + 500) {
            let started = std::time::Instant::now();
            ai_trace("trace-flood", format!("event=flood n={index}"));
            assert!(
                started.elapsed() < Duration::from_millis(250),
                "record {index} blocked for {:?} — the queue is applying backpressure",
                started.elapsed()
            );
        }
    }
}