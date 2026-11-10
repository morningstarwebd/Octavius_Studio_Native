//! Domain module: track_forward.rs
//!
//! Premiere-style Track Select Forward — native evaluation.
//!
//! TS `engine/track-select.ts` ran against the TS projection; the Rust port
//! (`octavius-app::timeline_ops::track_forward_selection`) now answers the
//! same question off the authoritative store, and the UI may delete its own
//! loop (non-shell dev builds keep the TS copy — there is no native store to
//! ask when outside the shell).
//!
//! Selection is UI state: this command READS the store, never writes it,
//! never creates history entries.

use crate::*;
use octavius_app::timeline_ops::track_forward_selection;

/// Boundary = the clicked clip's `display.from` (or `origin_ms` for empty
/// clicks); clips at/after the boundary on the anchor track — or every lane
/// when `all_tracks` (shift-click / empty click) — plus linked companions.
#[tauri::command]
pub(crate) fn octavius_track_forward_selection(
    state: State<'_, AppState>,
    anchor_clip_id: Option<String>,
    origin_ms: Option<f64>,
    all_tracks: Option<bool>,
) -> Result<Vec<String>, String> {
    let store = state.store.lock();
    Ok(track_forward_selection(
        &store,
        anchor_clip_id.as_deref(),
        origin_ms.unwrap_or(0.0),
        all_tracks.unwrap_or(false),
    ))
}
