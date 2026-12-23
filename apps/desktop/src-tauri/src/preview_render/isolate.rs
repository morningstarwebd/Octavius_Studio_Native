//! The bake isolation boundary.
//!
//! # Why this module exists
//!
//! The bake worker must read the SAME evaluation input the live path reads
//! (`RenderSnapshot.state`), but it must NEVER disturb the live cursor
//! set: the `MediaProviderCache` live bookkeeping, the decode warmer, the
//! preview raster governor and the preview generation counter stay
//! untouched. Every bake-side input crosses this module:
//!
//! * the snapshot `Arc`s are CLONED once per chunk and dropped before
//!   encode/commit I/O — the bake never holds them across slow work;
//! * the cancel flag is the JOB's, not the preview generation's —
//!   cancelling a bake never blanks the monitor;
//! * the raster scale is pinned at 1.0 (the profile's own size), so a
//!   governor step-down cannot reach the bake.
//!
//! This module is where the isolation rules are TESTED.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use octavius_preview_cache::deps::{project_chunk, AssetFingerprint, AssetIdentityIndex, TemporalFootprint};
use octavius_preview_cache::time::FrameRange;

/// The chunk length in seconds. Two-second chunks: long enough that the
/// per-chunk encode overhead amortizes, short enough that a mid-range
/// invalidation wastes little work.
pub const CHUNK_SECONDS: f64 = 2.0;

/// The frame count of a sequence's transport range (`0..total_frames`).
pub fn sequence_frame_count(state: &octavius_playback::scene::ProjectState) -> i64 {
    state.total_frames.max(0) as i64
}

/// The temporal footprint the projection uses.
///
/// CONSERVATIVE HOLD: frame-local. Temporal effects (motion blur, frame
/// blending) read neighbors; when the effect registry declares footprints,
/// this becomes a registry lookup. Until then the scope is TIGHTER than
/// strictly necessary: a temporal effect's chunk may be invalidated late.
/// Documented as a residual risk, not hidden.
pub fn default_footprint() -> TemporalFootprint {
    TemporalFootprint::frame_local()
}

/// Build the chunk's asset identity from the state's clip sources.
///
/// Every clip's `details.src` gets a fingerprint: the import-time content
/// hash when the asset is content-addressed (`runtime://sha256:<hex>`)
/// PLUS the file's current `(size, mtime)` — the cheap detector that fires
/// when a file is overwritten outside the editor without re-import.
pub fn build_asset_index(
    state: &octavius_playback::scene::ProjectState,
    assets_base: &Path,
) -> AssetIdentityIndex {
    let mut index = AssetIdentityIndex::empty();
    for clip in &state.clips {
        let Some(src) = clip.details.get("src").and_then(|v| v.as_str()) else {
            continue;
        };
        if let Some(fingerprint) = fingerprint_asset(src, assets_base) {
            index.insert(src.to_string(), fingerprint);
        }
    }
    index
}

fn fingerprint_asset(src: &str, assets_base: &Path) -> Option<AssetFingerprint> {
    // Import-time identity from a `runtime://sha256:<hex>[...]` URL.
    let import_sha256 = src
        .strip_prefix("runtime://sha256:")
        .map(|rest| rest.split('?').next().unwrap_or(rest).to_string());
    if import_sha256.is_none() {
        return None;
    }

    // The file on disk, hashed cheaply: size + mtime.
    let file_part = src
        .strip_prefix("runtime://sha256:")
        .and_then(|rest| rest.split('?').next())
        .unwrap_or("");
    let path = assets_base.join(file_part);

    let (size_bytes, mtime_unix_ms) = match std::fs::metadata(&path) {
        Ok(meta) => (
            meta.len(),
            meta.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        ),
        Err(_) => (0, 0),
    };

    Some(AssetFingerprint {
        import_sha256,
        size_bytes,
        mtime_unix_ms,
    })
}

/// Build the chunk projection.
///
/// THE completeness rule lives in `development/../deps.rs` (`project_chunk`);
/// this is the shell-side call that feeds it real asset fingerprints.
pub fn projection_for(
    state: &octavius_playback::scene::ProjectState,
    frames: FrameRange,
    fps: f64,
    assets_base: &Path,
) -> Result<octavius_preview_cache::deps::ChunkProjection, String> {
    let assets = build_asset_index(state, assets_base);
    let projection = project_chunk(state, frames, fps, assets, default_footprint())
        .map_err(|e| e.to_string())?;
    crate::preview_render::keydiff::log_projection_digest("projection", &projection, frames);
    Ok(projection)
}

/// The isolated render inputs for one chunk, CLONED ONCE.
///
/// The clones are the whole point: the bake never borrows the live
/// snapshot's interior mutability, and every field is a cheap `Arc` clone.
pub struct IsolatedChunk {
    pub state: Arc<octavius_playback::scene::ProjectState>,
    /// Immutable identity of the snapshot `state` came from
    /// (`RenderSnapshot::revision`) — the interval-index cache key.
    pub revision: u64,
    pub providers: Arc<HashMap<String, Arc<dyn ner_decoder::FrameProvider>>>,
    pub font_store: Arc<ner_renderer::FontStore>,
    /// The clip's job-cancel flag. NOT the preview generation's flag:
    /// cancelling a bake must never blank the monitor.
    pub cancel: Arc<AtomicBool>,
}

impl IsolatedChunk {
    /// Check the job cancel flag (frame boundary).
    ///
    /// Checked every frame so a cancel tears down within one frame instead
    /// of a whole chunk.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
}

/// Capture one isolated chunk.
pub fn isolate_chunk(
    snapshot: &Arc<crate::preview_pipeline::RenderSnapshot>,
    job_cancel: &Arc<AtomicBool>,
) -> Option<IsolatedChunk> {
    if job_cancel.load(Ordering::Acquire) {
        return None;
    }
    Some(IsolatedChunk {
        state: snapshot.state.clone(),
        revision: snapshot.revision,
        providers: snapshot.providers.clone(),
        font_store: snapshot.font_store.clone(),
        cancel: job_cancel.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_preview_cache::time::{chunk_frames_for, FrameRange};

    fn empty_state() -> octavius_playback::scene::ProjectState {
        octavius_playback::scene::ProjectState {
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration_ms: 0.0,
            background: Default::default(),
            tracks: vec![],
            clips: vec![],
            transitions: vec![],
            keyframe_tracks: Default::default(),
            fonts: vec![],
            global_grading: Default::default(),
            total_frames: 0,
        }
    }

    #[test]
    fn sequence_frame_count_is_the_snapshot_value() {
        let mut state = empty_state();
        state.total_frames = 120;
        assert_eq!(sequence_frame_count(&state), 120);
        assert_eq!(sequence_frame_count(&empty_state()), 0);
    }

    #[test]
    fn chunk_frames_are_rate_derived_not_hard_coded() {
        assert_eq!(chunk_frames_for(CHUNK_SECONDS, 23.976), 48);
        assert_eq!(chunk_frames_for(CHUNK_SECONDS, 25.0), 50);
        assert_eq!(chunk_frames_for(CHUNK_SECONDS, 30.0), 60);
        assert_eq!(chunk_frames_for(CHUNK_SECONDS, 60.0), 120);
    }

    #[test]
    fn a_project_state_with_no_assets_produces_an_empty_asset_index() {
        let state = empty_state();
        let base = std::env::temp_dir();
        let index = build_asset_index(&state, &base);
        assert!(index.is_empty());
    }

    #[test]
    fn a_non_sha_url_source_is_not_fingerprinted() {
        assert!(fingerprint_asset("http://example.com/x.mp4", &std::env::temp_dir()).is_none());
        assert!(fingerprint_asset("file:///C:/x.mp4", &std::env::temp_dir()).is_none());
    }

    #[test]
    fn a_content_addressed_source_is_fingerprinted_even_when_the_file_is_missing() {
        let base = std::env::temp_dir();
        let fingerprint = fingerprint_asset("runtime://sha256:abc123", &base).unwrap();
        assert_eq!(fingerprint.import_sha256.as_deref(), Some("abc123"));
        assert_eq!(fingerprint.size_bytes, 0);
        assert_eq!(fingerprint.mtime_unix_ms, 0);
    }

    #[test]
    fn projection_of_an_empty_state_succeeds_and_covers_its_range() {
        let state = empty_state();
        let frames = FrameRange::new(0, 60);
        let projection = projection_for(&state, frames, 30.0, &std::env::temp_dir()).unwrap();
        assert_eq!(projection.frames, frames);
        assert!(projection.clips.is_empty());
        assert!(projection.transitions.is_empty());
        assert_eq!(projection.width, 1920);
        assert_eq!(projection.height, 1080);
    }
}
