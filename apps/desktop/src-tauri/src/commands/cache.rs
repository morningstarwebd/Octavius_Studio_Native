//! Domain module: cache.rs

use crate::*;
use super::super::*;

// ---------------------------------------------------------------------------
// Frame cache ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 11.
//
// Rasterized preview frames, keyed by quantized frame index + render size. The
// render loop serves from here on a hit (skipping `render_monitor`) and stores
// on a miss. Invalidated on any content edit (see `octavius_dispatch`) and on
// project swap / undo / redo.
// ---------------------------------------------------------------------------

/// Cache usage snapshot (UI cache-bar / memory readout).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub frames: usize,
    pub capacity: usize,
    pub bytes: usize,
    pub revision: u64,
}

fn cache_stats_of(cache: &FrameCache) -> CacheStats {
    CacheStats {
        frames: cache.len(),
        capacity: cache.capacity(),
        bytes: cache.byte_len(),
        revision: cache.revision(),
    }
}

/// Current frame-cache usage.
#[tauri::command]
pub(crate) fn octavius_cache_stats(state: State<'_, AppState>) -> CacheStats {
    cache_stats_of(&state.frame_cache.lock())
}

/// Drop every cached frame (project swap / undo / redo / revision bump).
#[tauri::command]
pub(crate) fn octavius_cache_clear(state: State<'_, AppState>) {
    state.frame_cache.lock().clear();
}

/// Resize the cache; shrinking evicts the oldest frames immediately.
#[tauri::command]
pub(crate) fn octavius_cache_set_capacity(state: State<'_, AppState>, capacity: usize) -> CacheStats {
    state.frame_cache.lock().set_capacity(capacity);
    cache_stats_of(&state.frame_cache.lock())
}

/// Invalidate cached coverage at/after `from_ms` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the TS edit-invalidation
/// rule ("any clip edit drops baked/cached coverage at/after the edit time").
#[tauri::command]
pub(crate) fn octavius_cache_invalidate(state: State<'_, AppState>, from_ms: f64) {
    let fps = select_fps(&state.store.lock().project);
    state.frame_cache.lock().invalidate_from_ms(from_ms, fps);
}

/// Cache tier at a time ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â `"baked" | "cached" | "uncached"` (N4 cache-bar colors).
#[tauri::command]
pub(crate) fn octavius_cache_tier(state: State<'_, AppState>, time_ms: f64) -> String {
    match state.frame_cache.lock().tier_at(time_ms) {
        octavius_playback::frame_cache::CacheTier::Baked => "baked".to_string(),
        octavius_playback::frame_cache::CacheTier::Cached => "cached".to_string(),
        octavius_playback::frame_cache::CacheTier::Uncached => "uncached".to_string(),
    }
}

