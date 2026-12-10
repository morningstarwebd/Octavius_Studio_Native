//! The still path's cache fast path (channel B).
//!
//! A paused scrub/seek (`octavius_render_frame`) normally renders through
//! the paused preview context. When a VALIDATED cached segment covers the
//! frame, the still is served from the segment instead: the evaluator, the
//! media providers and the effects graph are never touched. The segment is
//! pinned for the whole decode so eviction cannot race it.

use std::path::Path;
use std::sync::Arc;

use octavius_preview_cache::codec::PreviewCodecPolicy;
use octavius_preview_cache::reader::SegmentSequentialReader;

use crate::AppState;

use super::service::PreviewRenderShared;

/// One frame from a validated cached segment, decoded on demand.
///
/// Invariants:
///
/// * the segment must be READY in the current table (content-key
///   validated, never "file exists");
/// * the table must be built from the CURRENT snapshot revision — a
///   lagging table describes PRE-EDIT pixels and is refused (same rule
///   as the reader's staleness gate);
/// * the cached pixels must match the REQUESTED size exactly — a
///   different size is a profile mismatch the still path refuses rather
///   than rescales (the still path's own raster ladder handles that;
///   silently rescaling a validated artifact would hide the mismatch);
/// * the lease lives for the whole decode.
pub fn cached_still(
    shared: &Arc<PreviewRenderShared>,
    frame_index: u64,
    width: u32,
    height: u32,
    current_revision: u64,
) -> Option<octavius_preview_cache::reader::DecodedFrame> {
    if !shared.enabled.load(std::sync::atomic::Ordering::Acquire) {
        return None;
    }
    let table = shared.table.load();
    // STALENESS GATE: the table carries the snapshot revision it was built
    // from; the SnapshotCache counter may already be ahead (an edit
    // landed). A lagging table describes PRE-EDIT pixels — refuse rather
    // than hand a stale frame to the monitor.
    if table.snapshot_revision != current_revision {
        tracing::debug!(
            target: "preview_render",
            frame = frame_index,
            table_rev = table.snapshot_revision,
            current_rev = current_revision,
            "cached_still refused: stale table revision",
        );
        return None;
    }
    let store = shared.store.clone();
    let hit = match super::resolver::resolve(frame_index, &table, |key| store.lookup(key)) {
        super::resolver::FrameSource::Cached(hit) if !hit.artifact_relative_path.is_empty() => hit,
        super::resolver::FrameSource::Cached(_) => {
            tracing::debug!(
                target: "preview_render",
                frame = frame_index,
                "cached_still refused: empty artifact path",
            );
            return None;
        }
        super::resolver::FrameSource::Live => {
            tracing::debug!(
                target: "preview_render",
                frame = frame_index,
                chunks = table.chunks.len(),
                "cached_still refused: live (no ready chunk covers frame)",
            );
            return None;
        }
    };
    if hit.width != width || hit.height != height {
        tracing::debug!(
            target: "preview_render",
            frame = frame_index,
            hit_w = hit.width,
            hit_h = hit.height,
            want_w = width,
            want_h = height,
            "cached_still refused: size mismatch",
        );
        return None;
    }
    let path = store.root().join(&hit.artifact_relative_path);
    // Pin for the WHOLE decode; dropped on every return path below.
    let lease = store.pin(&hit.key).ok()?;
    let mut reader =
        SegmentSequentialReader::open(
            Path::new(shared.ffmpeg.as_str()),
            &path,
            hit.width,
            hit.height,
            &PreviewCodecPolicy::default(),
        )
        .ok()?;
    let frame = match reader.frame_at(hit.ordinal) {
        Ok(frame) => frame,
        Err(error) => {
            reader.close();
            drop(lease);
            tracing::debug!(
                target: "preview_render",
                frame = frame_index,
                %error,
                "channel-B cached decode failed; falling back to live"
            );
            return None;
        }
    };
    reader.close();
    drop(lease);
    Some(frame)
}

/// Convenience wrapper resolving the service from AppState. `None` when the
/// pipeline never bound (no ffmpeg / no LOCALAPPDATA) — callers fall
/// through to the live render unchanged.
pub fn cached_still_for(
    app_state: &AppState,
    frame_index: u64,
    width: u32,
    height: u32,
) -> Option<octavius_preview_cache::reader::DecodedFrame> {
    let service = app_state.preview_render.get()?;
    cached_still(
        &service.shared,
        frame_index,
        width,
        height,
        app_state.preview_snapshot.revision(),
    )
}
