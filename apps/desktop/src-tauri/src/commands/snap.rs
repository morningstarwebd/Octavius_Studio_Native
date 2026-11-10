//! Domain module: snap.rs
//!
//! # Snap sessions — magnetic snap with hysteresis, native-side.
//!
//! The app's magnetic snap was ported to Rust in `octavius-app`
//! (`timeline_ops::snapping::SnapEngine`) but nothing called it: the live
//! drag evaluated `subsystems/snap-engine.ts` against the TS store every
//! pointer frame, so TS and Rust snap math could silently diverge and the
//! Rust port had no way to express `allowOverlap` (the live drag must pass
//! through its neighbours — the drop resolves overlaps via overwrite; a
//! clamp would freeze the drag on a full track).
//!
//! Now one session per drag gesture lives here:
//!
//!   - `octavius_snap_begin(clips, playheadMs)` — snapshot the gesture's
//!     clips once at gesture start (a few hundred clips; a couple hundred KB
//!     once per gesture, nothing at frame rate).
//!   - `octavius_snap_evaluate(sessionId, …)` — per pointer frame. The
//!     session persists hysteresis lock state across evaluations, which is
//!     the whole point — the TS `SnapEngine` singleton carried that state.
//!   - `octavius_snap_end(sessionId)` — drops the session at gesture end.
//!
//! Sessions are bounded: at most [`MAX_SESSIONS`] live sessions; idle
//! sessions older than [`SESSION_IDLE_EVICT`] are evicted on begin (oldest
//! first), so an abandoned drag cannot leak memory.
//!
//! Role split (2026-11-10): the pointer-frame hot path evaluates snap
//! synchronously in TS (`subsystems/snap-engine.ts`) — an IPC round trip
//! per frame made the live drag laggy and could fail silently to a raw
//! pointer in non-shell dev builds (the TS singleton and the Rust port are
//! kept as two authorities over the SAME algorithm for the frame path;
//! the drop commit itself applies the native `RESOLVE_OVERWRITE` command,
//! so data convergence is Rust's either way). The session commands below
//! remain the native-authority evaluator for callers outside the pointer
//! hot path (programmatic gestures, future shell-native drag), validated
//! by `src/tests/snap_session_tests.rs`.

use crate::*;
use octavius_app::timeline_ops::snapping::SnapEngine;
use octavius_core::commands::TrimEdge;
use octavius_core::model::Clip;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

struct SnapSession {
    engine: SnapEngine,
    clips: Vec<Clip>,
    playhead_ms: f64,
    last_touched: Instant,
}

static SNAP_SESSIONS: Mutex<Option<HashMap<u64, SnapSession>>> = Mutex::new(None);
static SNAP_NEXT_ID: AtomicU64 = AtomicU64::new(1);
const MAX_SESSIONS: usize = 64;
const SESSION_IDLE_EVICT: Duration = Duration::from_secs(120);

fn lock_sessions() -> Result<MutexGuard<'static, Option<HashMap<u64, SnapSession>>>, String> {
    SNAP_SESSIONS
        .lock()
        .map_err(|e| format!("snap session registry poisoned: {e}"))
}

fn evict_stale(map: &mut HashMap<u64, SnapSession>) {
    let now = Instant::now();
    map.retain(|_, s| now.duration_since(s.last_touched) < SESSION_IDLE_EVICT);
    while map.len() >= MAX_SESSIONS {
        let Some(oldest) = map.iter().min_by_key(|(_, s)| s.last_touched).map(|(id, _)| *id)
        else {
            break;
        };
        map.remove(&oldest);
    }
}

/// Output of one magnetic-snap evaluation. Mirrors the TS
/// `MagneticSnapResult` so the drag session can swap its snap call 1:1.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SnapEvaluateOut {
    pub position: f64,
    pub in_magnetic_zone: bool,
    pub locked: bool,
    pub snap_edge: Option<f64>,
    /// "start" | "end"
    pub snap_edge_type: Option<String>,
    pub boundary_clip_id: Option<String>,
}

/// Begin a snap session for one drag gesture. The gesture's clips are
/// snapshotted once — magnetic snap uses only boundary positions of other
/// lanes, which do not move during a drag (the dragged clip is excluded by
/// id).
#[tauri::command]
pub(crate) fn octavius_snap_begin(
    clips: Vec<Clip>,
    playhead_ms: Option<f64>,
) -> Result<u64, String> {
    let mut guard = lock_sessions()?;
    let map = guard.get_or_insert_with(Default::default);
    evict_stale(map);
    let id = SNAP_NEXT_ID.fetch_add(1, Ordering::Relaxed);
    map.insert(
        id,
        SnapSession {
            engine: SnapEngine::default(),
            clips,
            playhead_ms: playhead_ms.unwrap_or(0.0),
            last_touched: Instant::now(),
        },
    );
    Ok(id)
}

/// Evaluate magnetic snap for one pointer frame. Carries hysteresis lock
/// state across calls (that state is the whole reason a session exists).
#[tauri::command]
pub(crate) fn octavius_snap_evaluate(
    session_id: u64,
    desired_ms: f64,
    clip_duration_ms: f64,
    pixels_per_ms: f64,
    exclude_clip_id: String,
    track_id: String,
    snap_enabled: Option<bool>,
    allow_overlap: Option<bool>,
) -> Result<SnapEvaluateOut, String> {
    let mut guard = lock_sessions()?;
    let map = guard.get_or_insert_with(Default::default);
    let session = map
        .get_mut(&session_id)
        .ok_or_else(|| format!("unknown snap session {session_id} (stale id or registry evicted)"))?;
    session.last_touched = Instant::now();
    if let Some(on) = snap_enabled {
        session.engine.enabled = on;
    }
    let snap = session.engine.magnetic_snap(
        desired_ms,
        clip_duration_ms,
        pixels_per_ms.max(1e-9),
        &exclude_clip_id,
        &track_id,
        &session.clips,
        session.playhead_ms,
        allow_overlap.unwrap_or(true),
    );
    Ok(SnapEvaluateOut {
        position: snap.position,
        in_magnetic_zone: snap.in_magnetic_zone,
        locked: snap.locked,
        snap_edge: snap.snap_edge,
        snap_edge_type: snap.snap_edge_type.map(|e| match e {
            TrimEdge::Left => "start".to_string(),
            TrimEdge::Right => "end".to_string(),
        }),
        boundary_clip_id: snap.boundary_clip_id,
    })
}

/// End the session (gesture committed or cancelled). Returns true if a
/// session was live. Idempotent by construction.
#[tauri::command]
pub(crate) fn octavius_snap_end(session_id: u64) -> bool {
    match lock_sessions() {
        Ok(mut guard) => guard
            .get_or_insert_with(Default::default)
            .remove(&session_id)
            .is_some(),
        Err(_) => false,
    }
}
