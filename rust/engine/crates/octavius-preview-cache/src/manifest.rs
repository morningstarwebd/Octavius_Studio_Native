//! The persisted manifest for a preview segment, and the provenance vs
//! presentation-identity split.

use serde::{Deserialize, Serialize};

use crate::key::PreviewSegmentKey;

/// The durable state of a persisted artifact.
///
/// Only two states are durable. `Queued` and `Rendering` are RUNTIME job
/// states — a job that was queued is not proof that a file exists, so they
/// are never persisted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PersistedArtifactStatus {
    /// Committed, validated, and matching the key it was committed under.
    Ready,
    /// Written but failed validation. Quarantined: never served, never
    /// green, cleaned up by the disk LRU.
    Quarantined {
        /// Why it was quarantined. Diagnostic only.
        reason: String,
    },
}

impl PersistedArtifactStatus {
    /// True when the artifact may be served.
    pub fn is_servable(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// A persisted, validated preview segment.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSegmentManifest {
    /// The content identity this artifact was committed under.
    pub key: PreviewSegmentKey,
    /// The artifact's path, RELATIVE to the preview cache root. Never
    /// absolute, never containing `..`.
    pub artifact_relative_path: String,
    /// The codec id.
    pub codec_id: String,
    /// The delivered width.
    pub width: u32,
    /// The delivered height.
    pub height: u32,
    /// The canonical frame-rate identity (bit-exact).
    pub fps: crate::fps::FpsKey,
    /// The first timeline frame in the segment.
    pub chunk_start_frame: i64,
    /// The exclusive last timeline frame in the segment.
    pub chunk_end_frame_exclusive: i64,
    /// How many frames the segment must contain.
    pub expected_frame_count: u64,
    /// How many frames it actually contains. Equal to the expected count for
    /// a `Ready` artifact.
    pub encoded_frame_count: u64,
    /// The artifact's size on disk.
    pub byte_length: u64,
    /// The SHA-256 of the artifact's bytes.
    pub content_sha256: String,
    /// The renderer implementation version.
    pub renderer_build_id: String,
    /// The digest of the chunk's EVALUATED SCENES at bake time.
    ///
    /// WHAT IT PROVES: the evaluator produced the same scene for every
    /// frame in the chunk at bake time as it does at commit time. It
    /// detects a MID-BAKE DRIFT — the project changed under the worker in a
    /// way the structural key did not anticipate.
    ///
    /// WHAT IT DOES NOT PROVE:
    /// * nothing about the pixels (that is `content_sha256` over the
    ///   artifact bytes plus the lossless round-trip test), and
    /// * nothing about a field omitted from the projection — both this
    ///   digest and the structural key would drop the same field.
    ///
    /// Projection-omission risk is covered by the coverage tables in
    /// `key.rs`, NOT by this digest.
    pub evaluated_scene_digest: String,
    /// When the artifact was committed.
    pub committed_at_unix_ms: u64,
    /// The durable state.
    pub status: PersistedArtifactStatus,
}

impl PreviewSegmentManifest {
    /// The number of frames this segment covers.
    pub fn frame_count(&self) -> u64 {
        self.chunk_end_frame_exclusive
            .saturating_sub(self.chunk_start_frame) as u64
    }

    /// True when the artifact may be served.
    pub fn is_servable(&self) -> bool {
        self.status.is_servable()
    }
}

/// ARTIFACT PROVENANCE — what the artifact IS.
///
/// Immutable. Belongs to the persistent segment. **Never** stamped onto a
/// published frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentProvenance {
    /// The content identity.
    pub key: PreviewSegmentKey,
    /// The SHA-256 of the artifact's bytes.
    pub content_sha256: String,
    /// The renderer implementation version.
    pub renderer_build_id: String,
    /// When the artifact was baked.
    pub baked_at_unix_ms: u64,
    /// The project revision AT BAKE TIME.
    ///
    /// DIAGNOSTIC ONLY. It is never used as a presentation identity: an
    /// UNDO restores the earlier pixels at a LATER revision, and a frame
    /// stamped with the bake revision would be rejected by the ring's
    /// staleness gate.
    pub baked_at_revision: u64,
}

impl SegmentProvenance {
    /// Build the provenance of a baked artifact.
    pub fn from_manifest(manifest: &PreviewSegmentManifest, baked_at_revision: u64) -> Self {
        Self {
            key: manifest.key.clone(),
            content_sha256: manifest.content_sha256.clone(),
            renderer_build_id: manifest.renderer_build_id.clone(),
            baked_at_unix_ms: manifest.committed_at_unix_ms,
            baked_at_revision,
        }
    }
}

/// The state of a chunk as the timeline bar sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreviewSegmentState {
    /// No artifact exists for the current expected key.
    Missing,
    /// A job is queued. NO claim that pixels exist.
    Queued,
    /// Frames are being rendered/encoded. NOT playable as a complete
    /// artifact yet.
    Rendering,
    /// All frames present, finalized, validated, and matching the current
    /// expected key.
    Ready,
    /// The expected key changed. The old file may remain on disk for reuse,
    /// but it is NEVER served as current.
    Stale,
    /// The job failed, a required element is unsupported, media is missing,
    /// or validation failed.
    Failed,
}

impl PreviewSegmentState {
    /// True when the segment may be served.
    pub fn is_servable(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// The status of one chunk, as published to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSegmentStatus {
    /// The chunk's first frame.
    pub start_frame: i64,
    /// The chunk's exclusive last frame.
    pub end_frame_exclusive: i64,
    /// The state.
    pub state: PreviewSegmentState,
    /// A short hash of the EXPECTED key, for tooltips and log correlation.
    pub expected_key_hash: String,
    /// The artifact's content hash, when there is one.
    pub content_sha256: Option<String>,
    /// Frames completed so far.
    pub completed_frames: u64,
    /// Frames in the chunk.
    pub total_frames: u64,
    /// A typed failure code.
    pub failure_code: Option<String>,
    /// A human-readable failure message.
    pub failure_message: Option<String>,
}

impl PreviewSegmentStatus {
    /// A `Missing` status for a chunk.
    pub fn missing(frames: crate::time::FrameRange) -> Self {
        Self {
            start_frame: frames.start_inclusive,
            end_frame_exclusive: frames.end_exclusive,
            state: PreviewSegmentState::Missing,
            expected_key_hash: String::new(),
            content_sha256: None,
            completed_frames: 0,
            total_frames: frames.len() as u64,
            failure_code: None,
            failure_message: None,
        }
    }
}
