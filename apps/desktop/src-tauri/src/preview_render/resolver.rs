//! The shared frame-source resolver.
//!
//! ONE function answers "is this frame cached or live" for BOTH delivery
//! channels:
//!
//! * channel A — the continuous playback worker (`SegmentReaderWorker`), and
//! * channel B — the paused scrub/still path (`octavius_render_frame`).
//!
//! Two hand-rolled decisions would drift; this one cannot. It is pure and
//! unit-tested without a Tauri app.

use octavius_preview_cache::key::PreviewSegmentKey;
use octavius_preview_cache::manifest::{PreviewSegmentManifest, PreviewSegmentState, SegmentProvenance};
use octavius_preview_cache::table::ChunkStatusTable;

/// The frame source for a requested frame.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameSource {
    /// A validated cached segment covers this frame.
    Cached(CachedSegment),
    /// No validated cached segment covers this frame; render live.
    Live,
}

/// Everything needed to serve one cached frame.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedSegment {
    /// The content key of the covering segment.
    pub key: PreviewSegmentKey,
    /// The frame's ordinal INSIDE the segment (0-based).
    pub ordinal: u64,
    /// The segment path RELATIVE to the cache root.
    pub artifact_relative_path: String,
    /// The delivered dimensions.
    pub width: u32,
    pub height: u32,
    /// The artifact's provenance. DIAGNOSTIC: presentation stamps the
    /// CURRENT generation/revision at publish time, never this.
    pub provenance: Option<SegmentProvenance>,
}

/// Resolve the source for `frame_index`.
///
/// The table answers "which chunk?". The artifact path comes from the
/// store, looked up through `lookup_manifest` so this function stays pure
/// and can be unit-tested without a real store.
pub fn resolve(
    frame_index: u64,
    table: &ChunkStatusTable,
    lookup_manifest: impl Fn(&PreviewSegmentKey) -> Option<PreviewSegmentManifest>,
) -> FrameSource {
    if table.chunks.is_empty() {
        return FrameSource::Live;
    }
    let idx = frame_index as i64;
    let Some(status) = table.chunk_for(idx) else {
        return FrameSource::Live;
    };
    if status.state != PreviewSegmentState::Ready {
        return FrameSource::Live;
    }
    let Some(manifest) = lookup_manifest(&status.key) else {
        return FrameSource::Live;
    };
    if !manifest.is_servable() {
        return FrameSource::Live;
    }
    let ordinal = (idx - status.key.frames.start_inclusive) as u64;
    FrameSource::Cached(CachedSegment {
        key: status.key.clone(),
        ordinal,
        artifact_relative_path: manifest.artifact_relative_path,
        width: manifest.width,
        height: manifest.height,
        provenance: status.provenance.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_preview_cache::key::PreviewSegmentKey;
    use octavius_preview_cache::manifest::PreviewSegmentManifest;
    use octavius_preview_cache::table::ChunkStatus;
    use octavius_preview_cache::time::FrameRange;

    fn key(frames: FrameRange) -> PreviewSegmentKey {
        PreviewSegmentKey {
            schema_version: 1,
            sequence_id: "seq".into(),
            frames,
            dependency_hash: "d".repeat(64),
            profile_hash: "p".repeat(64),
        }
    }

    fn manifest_for(frames: FrameRange) -> PreviewSegmentManifest {
        PreviewSegmentManifest {
            key: key(FrameRange::new(0, 0)),
            artifact_relative_path: format!("artifacts/seq/p/{}.mp4", key(frames).artifact_stem()),
            codec_id: "h264".into(),
            width: 1280,
            height: 720,
            fps: octavius_preview_cache::fps::FpsKey::from_fps(30.0).unwrap(),
            chunk_start_frame: frames.start_inclusive,
            chunk_end_frame_exclusive: frames.end_exclusive,
            expected_frame_count: frames.len() as u64,
            encoded_frame_count: frames.len() as u64,
            byte_length: 12_345,
            content_sha256: "c".repeat(64),
            renderer_build_id: "preview-render-v1".into(),
            evaluated_scene_digest: "e".repeat(64),
            committed_at_unix_ms: 0,
            status: octavius_preview_cache::manifest::PersistedArtifactStatus::Ready,
        }
    }

    fn ready_table(frames: FrameRange) -> ChunkStatusTable {
        let mut table = ChunkStatusTable::empty();
        table.chunks.insert(
            frames,
            ChunkStatus {
                key: key(frames),
                state: PreviewSegmentState::Ready,
                provenance: None,
            },
        );
        table
    }

    fn lookup(frames: FrameRange) -> impl Fn(&PreviewSegmentKey) -> Option<PreviewSegmentManifest> {
        move |_k| Some(manifest_for(frames))
    }

    #[test]
    fn a_ready_chunk_resolves_cached_with_the_correct_ordinal() {
        let frame_range = FrameRange::new(120, 180);
        let table = ready_table(frame_range);
        match resolve(125, &table, lookup(frame_range)) {
            FrameSource::Cached(hit) => {
                assert_eq!(hit.ordinal, 5);
                assert_eq!(hit.key.frames, frame_range);
                assert_eq!(hit.width, 1280);
                assert_eq!(hit.height, 720);
                assert_eq!(
                    hit.artifact_relative_path,
                    "artifacts/seq/p/dddddddddddddddd_00000120_00000180.mp4"
                );
            }
            _ => panic!("expected a cache hit"),
        }
    }

    #[test]
    fn the_first_frame_of_a_chunk_is_ordinal_zero() {
        let frame_range = FrameRange::new(120, 180);
        let table = ready_table(frame_range);
        match resolve(120, &table, lookup(frame_range)) {
            FrameSource::Cached(hit) => assert_eq!(hit.ordinal, 0),
            _ => panic!("expected a cache hit"),
        }
    }

    #[test]
    fn the_last_frame_of_a_half_open_chunk_is_ordinal_len_minus_one() {
        let frame_range = FrameRange::new(120, 180);
        let table = ready_table(frame_range);
        match resolve(179, &table, lookup(frame_range)) {
            FrameSource::Cached(hit) => assert_eq!(hit.ordinal, 59),
            _ => panic!("expected a cache hit"),
        }
    }

    #[test]
    fn a_frame_outside_every_chunk_resolves_live() {
        let frame_range = FrameRange::new(120, 180);
        let table = ready_table(frame_range);
        assert_eq!(resolve(0, &table, lookup(frame_range)), FrameSource::Live);
        assert_eq!(resolve(180, &table, lookup(frame_range)), FrameSource::Live);
    }

    #[test]
    fn an_empty_table_resolves_live() {
        assert_eq!(
            resolve(0, &ChunkStatusTable::empty(), |_| None),
            FrameSource::Live
        );
    }

    #[test]
    fn a_manifest_lookup_miss_resolves_live() {
        let frame_range = FrameRange::new(0, 60);
        let table = ready_table(frame_range);
        assert_eq!(resolve(10, &table, |_| None as Option<PreviewSegmentManifest>), FrameSource::Live);
    }

    #[test]
    fn a_quarantined_manifest_resolves_live() {
        let frame_range = FrameRange::new(0, 60);
        let table = ready_table(frame_range);
        let mut m = manifest_for(frame_range);
        m.status = octavius_preview_cache::manifest::PersistedArtifactStatus::Quarantined {
            reason: "x".into(),
        };
        assert_eq!(resolve(10, &table, |_| Some(m.clone())), FrameSource::Live);
    }

    #[test]
    fn a_missing_or_stale_chunk_resolves_live() {
        let frames = FrameRange::new(0, 60);
        let mut missing = ChunkStatusTable::empty();
        missing.chunks.insert(
            frames,
            ChunkStatus {
                key: key(frames),
                state: PreviewSegmentState::Missing,
                provenance: None,
            },
        );
        assert_eq!(resolve(10, &missing, lookup(frames)), FrameSource::Live);
        let mut rendering = missing.clone();
        rendering.chunks.get_mut(&frames).unwrap().state = PreviewSegmentState::Rendering;
        assert_eq!(resolve(10, &rendering, lookup(frames)), FrameSource::Live);
        let mut stale = rendering.clone();
        stale.chunks.get_mut(&frames).unwrap().state = PreviewSegmentState::Stale;
        assert_eq!(resolve(10, &stale, lookup(frames)), FrameSource::Live);
        let mut failed = stale.clone();
        failed.chunks.get_mut(&frames).unwrap().state = PreviewSegmentState::Failed;
        assert_eq!(resolve(10, &failed, lookup(frames)), FrameSource::Live);
    }
}
