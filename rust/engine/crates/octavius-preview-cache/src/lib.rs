//! The persistent, content-addressed timeline preview artifact cache.
//!
//! # What this crate is
//!
//! A **native-first** cache of fully composited timeline previews. When the
//! user invokes "Render Previews / Render In-to-Out", the editor renders
//! the complete composition for every frame of the chosen range, encodes
//! those frames into frame-accurate preview segments, validates them, and
//! commits them under a content key. During playback the editor prefers a
//! validated cached segment over re-running the effect graph.
//!
//! # What this crate is NOT
//!
//! * It is NOT a renderer. Frames are produced by the existing
//!   `ner-renderer` pipeline, through the shell's `preview_render` module.
//!   This crate owns no pixel logic, so there is exactly one pixel
//!   authority in the product.
//! * It is NOT a second Program Monitor. Cached frames are delivered
//!   through the existing ring and sink.
//! * It is NOT a per-effect bake. The artifact is the FINAL composited
//!   raster, so a user never has to configure caching per effect,
//!   transition or layer.
//!
//! # The central correctness contract
//!
//! A segment is valid by **content identity**, not by project revision.
//! `expected_segment_key` hashes the canonical, chunk-scoped projection of
//! the evaluation input together with the profile and the renderer
//! version. An edit therefore invalidates only the chunks it actually
//! touches, and an UNDO restores an old key and reuses the old artifact.
//!
//! The projection's completeness argument, the sort discipline and the
//! external-asset identity rules live in `deps.rs` and `canonical.rs`.

#![forbid(unsafe_code)]

pub mod canonical;
pub mod codec;
pub mod deps;
pub mod encoder;
pub mod error;
pub mod fps;
pub mod key;
pub mod manifest;
pub mod profile;
pub mod queue;
pub mod reader;
pub mod store;
pub mod table;
pub mod time;

pub use canonical::{sha256_hex, CanonicalWriter};
pub use codec::{PreviewCodecPolicy, SegmentProbe};
pub use deps::{
    AssetFingerprint, AssetIdentityIndex, ChunkProjection, FontIdentity, TemporalFootprint,
};
pub use encoder::{probe_segment, PreviewSegmentEncoder};
pub use error::{PlanError, PreviewError};
pub use fps::FpsKey;
pub use key::{
    expected_segment_key, ExpectedKeyMemo, PreviewSegmentKey, PREVIEW_CACHE_SCHEMA_VERSION,
};
pub use manifest::{
    PersistedArtifactStatus, PreviewSegmentManifest, PreviewSegmentState, PreviewSegmentStatus,
    SegmentProvenance,
};
pub use profile::{build_profile, scaled_canvas, PreviewQualityTier, PreviewRenderProfile};
pub use queue::{
    ChunkJob, EnqueueOutcome, PreviewJob, PreviewJobPriority, PreviewJobState, PreviewRenderQueue,
};
pub use reader::{DecodedFrame, SegmentSequentialReader};
pub use store::{CachePolicy, PreviewArtifactStore, ReaderLease, ReconcileReport};
pub use table::{ChunkStatus, ChunkStatusTable, StatusTableHolder};
pub use time::{plan_chunks, FrameRange};

/// The renderer implementation version.
///
/// Bump when ANY change to the evaluator, the render graph, the renderer,
/// the effects or the transitions could change the pixels of an
/// already-baked frame. This invalidates every persisted preview segment
/// (they become stale for the profile) — the disk LRU cleans them up; no
/// project edit is made.
///
/// This is a hand-bumped constant, not a VCS hash: the product builds
/// without VCS metadata, and a build-dependent key would make the cache
/// unusable across a rebuild.
pub const RENDERER_BUILD_ID: &str = "preview-render-v1";

/// The default preview cache root, relative to the per-user application
/// cache directory.
///
/// The repository already uses `%LOCALAPPDATA%\OctaviusStudio\cache\fonts`
/// for the font cache (`octavius-playback/src/scene.rs`), so the preview
/// cache follows the same convention.
pub fn default_cache_root() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("OctaviusStudio")
        .join("cache")
        .join("preview-render")
        .join("v1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_cache_root_follows_the_font_cache_convention() {
        let root = default_cache_root();
        assert!(root.ends_with("OctaviusStudio/cache/preview-render/v1"));
    }
}
