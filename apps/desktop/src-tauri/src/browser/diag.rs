//! Permanent browser + Agent X diagnostics foundation.
//!
//! WHY THIS EXISTS: browser failures (`BROWSER_HWND_FAILED`, CDP timeouts,
//! visibility loss, agent ownership rejections) were previously diagnosable
//! only by guessing. This module gives every browser operation a correlation
//! ID (`launch_id`), stage timing, and a bounded in-memory ring that both the
//! terminal (via `tracing` + `ai_trace` file mirror) and the in-app
//! diagnostics panel (via `octavius_browser_diag_snapshot`) can read.
//!
//! Design rules:
//! - One line per event, greppable: `event=... launch_id=... key=value`.
//! - Never blocks the caller on disk: delegates persistence to `ai_trace`
//!   (which already owns the writer thread + file rotation).
//! - Secrets redacted via `crate::ai::security::redact_secrets`.
//! - Ring is bounded (300 records) so diagnostics can never grow memory.
//! - `tracing` events use target `octavius_browser` so `RUST_LOG` filtering
//!   and the terminal running `tauri dev` show them without extra setup.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// How many diagnostic records are kept for the in-app panel.
const RING_CAPACITY: usize = 300;

/// Monotonic launch counter backing `new_launch_id`.
static LAUNCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// Bounded ring of recent records, newest at the back.
fn ring() -> &'static Mutex<VecDeque<DiagRecord>> {
    static RING: OnceLock<Mutex<VecDeque<DiagRecord>>> = OnceLock::new();
    RING.get_or_init(|| Mutex::new(VecDeque::with_capacity(RING_CAPACITY)))
}

/// Last failed browser operation, kept (not cleared on read) so the panel can
/// show "what failed last" even after later successful polls.
fn last_failure_slot() -> &'static Mutex<Option<DiagRecord>> {
    static SLOT: OnceLock<Mutex<Option<DiagRecord>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// One structured diagnostic record.
///
/// `ts` is the same `YYYY-MM-DDTHH:MM:SS.mmmZ` shape `ai::trace` uses so
/// terminal lines and panel rows join on timestamps without conversion.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagRecord {
    pub ts: String,
    pub level: String,
    pub subsystem: String,
    pub event: String,
    pub launch_id: String,
    pub detail: String,
}

/// Snapshot served to the in-app diagnostics panel.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagSnapshot {
    pub events: Vec<DiagRecord>,
    pub last_failure: Option<DiagRecord>,
    pub trace_path: String,
}

fn iso_utc_now() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    // Reuse the same civil-from-days conversion as ai::trace (duplicated here
    // to avoid exposing that helper; both produce identical shapes).
    let secs = (ms / 1000) as i64;
    let rem_ms = (ms % 1000) as u32;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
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
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{rem_ms:03}Z",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

/// Allocate a new correlation ID for one ensure/launch attempt.
///
/// Shape: `b-<seq>-<entry>` e.g. `b-000123-manual-ui`. The entry is the
/// caller-supplied origin (`manual-ui`, `agent-open`, `research-start`,
/// `restore`, `startup`, ...), sanitized to `[a-z0-9-]`.
pub fn new_launch_id(entry: &str) -> String {
    let seq = LAUNCH_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let mut clean: String = entry
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    if clean.is_empty() {
        clean = "unknown".to_string();
    }
    clean.truncate(24);
    format!("b-{seq:06}-{clean}")
}

/// Core emit: durable file line (via `ai_trace`), terminal line (via
/// `tracing` with target `octavius_browser`), and in-memory ring push.
///
/// `level` is one of `INFO`, `WARN`, `ERROR`, `DEBUG`.
pub fn emit(level: &str, event: &str, launch_id: &str, detail: &str) {
    let safe = crate::ai::security::redact_secrets(&detail.replace(['\r', '\n'], " "));
    let ts = iso_utc_now();
    // Durable + stdout mirror (ai_trace prints as well as appends to file).
    crate::ai::trace::ai_trace(
        event,
        format!("launch_id={launch_id} level={level} {safe}"),
    );
    // Terminal-structured line for the dev console / RUST_LOG consumers.
    let line = format!("{ts} {level:<5} subsystem=browser event={event} launch_id={launch_id} {safe}");
    match level {
        "ERROR" => tracing::error!(target: "octavius_browser", "{line}"),
        "WARN" => tracing::warn!(target: "octavius_browser", "{line}"),
        "DEBUG" => tracing::debug!(target: "octavius_browser", "{line}"),
        _ => tracing::info!(target: "octavius_browser", "{line}"),
    }
    let record = DiagRecord {
        ts,
        level: level.to_string(),
        subsystem: "browser".to_string(),
        event: event.to_string(),
        launch_id: launch_id.to_string(),
        detail: safe,
    };
    if level == "ERROR" {
        *last_failure_slot()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(record.clone());
    }
    let mut guard = ring().lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= RING_CAPACITY {
        guard.pop_front();
    }
    guard.push_back(record);
}

/// Agent X emit: same ring/terminal/file path, subsystem `agent`, so agent
/// task/action lines correlate with browser lines by `launch_id`/`task_id`.
pub fn emit_agent(
    level: &str,
    event: &str,
    correlation: impl AsRef<str>,
    detail: impl AsRef<str>,
) {
    let correlation = correlation.as_ref();
    let safe = crate::ai::security::redact_secrets(&detail.as_ref().replace(['\r', '\n'], " "));
    let ts = iso_utc_now();
    crate::ai::trace::ai_trace(
        event,
        format!("{correlation} level={level} {safe}"),
    );
    let line =
        format!("{ts} {level:<5} subsystem=agent event={event} {correlation} {safe}");
    match level {
        "ERROR" => tracing::error!(target: "octavius_browser", "{line}"),
        "WARN" => tracing::warn!(target: "octavius_browser", "{line}"),
        "DEBUG" => tracing::debug!(target: "octavius_browser", "{line}"),
        _ => tracing::info!(target: "octavius_browser", "{line}"),
    }
    let record = DiagRecord {
        ts,
        level: level.to_string(),
        subsystem: "agent".to_string(),
        event: event.to_string(),
        launch_id: correlation.to_string(),
        detail: safe,
    };
    if level == "ERROR" {
        *last_failure_slot()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(record.clone());
    }
    let mut guard = ring().lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= RING_CAPACITY {
        guard.pop_front();
    }
    guard.push_back(record);
}

pub fn info(event: &str, launch_id: &str, detail: impl AsRef<str>) {
    emit("INFO", event, launch_id, detail.as_ref());
}

pub fn warn(event: &str, launch_id: &str, detail: impl AsRef<str>) {
    emit("WARN", event, launch_id, detail.as_ref());
}

pub fn error(event: &str, launch_id: &str, detail: impl AsRef<str>) {
    emit("ERROR", event, launch_id, detail.as_ref());
}

/// Recent records, oldest first. Callers filter by subsystem/event/launch_id.
pub fn snapshot() -> Vec<DiagRecord> {
    ring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect()
}

/// Last failed operation, if any.
pub fn last_failure() -> Option<DiagRecord> {
    last_failure_slot()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn snapshot_envelope() -> DiagSnapshot {
    DiagSnapshot {
        events: snapshot(),
        last_failure: last_failure(),
        trace_path: crate::ai::trace::ai_trace_path(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_ids_are_unique_and_sanitized() {
        let a = new_launch_id("manual-ui");
        let b = new_launch_id("manual-ui");
        assert_ne!(a, b);
        assert!(a.starts_with("b-"), "unexpected shape: {a}");
        assert!(a.ends_with("manual-ui"), "unexpected shape: {a}");
        let weird = new_launch_id("Agent Open!!");
        assert!(
            weird.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "unsanitized: {weird}"
        );
    }

    #[test]
    fn error_records_become_last_failure() {
        let id = new_launch_id("test");
        error("diag-selftest-failed", &id, "stage=unit-test ok=true");
        let last = last_failure().expect("error must set last_failure");
        assert_eq!(last.event, "diag-selftest-failed");
        assert_eq!(last.launch_id, id);
    }

    #[test]
    fn ring_is_bounded() {
        let id = new_launch_id("test");
        for i in 0..(RING_CAPACITY + 50) {
            info("diag-selftest-fill", &id, format!("n={i}"));
        }
        assert!(snapshot().len() <= RING_CAPACITY);
    }

    #[test]
    fn secrets_never_reach_the_ring() {
        let id = new_launch_id("test");
        info(
            "diag-selftest-secret",
            &id,
            "token=sk-abcdefghijklmnopqrstuvwxyz1234",
        );
        let events = snapshot();
        let found = events
            .iter()
            .rev()
            .find(|r| r.event == "diag-selftest-secret")
            .expect("record missing");
        assert!(
            !found.detail.contains("sk-abcdefghij"),
            "secret leaked: {}",
            found.detail
        );
    }
}
