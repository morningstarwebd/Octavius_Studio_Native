//! The persistent segment key: the identity of a chunk's CONTENT.
//!
//! A segment is valid by CONTENT IDENTITY, not by project revision. An edit
//! invalidates the chunks it actually touches; an unrelated edit leaves the
//! rest of the sequence cached, and an UNDO naturally restores an old key
//! and therefore reuses the old artifact.
//!
//! That is why the project revision is NOT in the key. If it were, every
//! edit would flush the whole sequence and the cache would never be worth
//! anything.

use serde::{Deserialize, Serialize};

use crate::canonical::{sha256_hex, CanonicalWriter};
use crate::deps::ChunkProjection;
use crate::error::PreviewError;
use crate::profile::PreviewRenderProfile;
use crate::time::FrameRange;

/// The cache schema version.
///
/// Bump when the canonicalization or the manifest interpretation changes.
/// Old segments then fail the schema check and are cleaned up by the disk
/// LRU — never by a project edit.
///
/// v2: `max_edge` removed from the profile hash (derivation clamp, not
/// rendered-output identity). Profile and dependency hashes change;
/// v1 artifacts become unreachable by exact-key lookup (safe miss →
/// rebake) and age out via the disk LRU. No incorrect reuse is possible:
/// lookup is by full key equality and v2 keys differ structurally
/// (schema_version field + both hashes).
/// v3 (R0-B2): the projection now hashes every pixel-affecting dependency
/// that was previously omitted (clip name, merged-entry interiors and their
/// keyframe tracks, transition direction), and the profile hash carries the
/// rendering profile. v2 artifacts are unreachable by exact-key lookup (safe
/// miss -> rebake) and age out via the disk LRU; no incorrect reuse is
/// possible because lookup is by full-key equality.
pub const PREVIEW_CACHE_SCHEMA_VERSION: u32 = 3;

/// The identity of a chunk's content.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSegmentKey {
    /// The cache schema version.
    pub schema_version: u32,
    /// The stable sequence id.
    pub sequence_id: String,
    /// The chunk's frame range.
    pub frames: FrameRange,
    /// The SHA-256 of the canonical chunk projection.
    pub dependency_hash: String,
    /// The SHA-256 of the canonical profile.
    pub profile_hash: String,
}

impl PreviewSegmentKey {
    /// The on-disk filename stem.
    ///
    /// `dependency_hash` is ALREADY a lowercase hex string, so it is used as
    /// a string — NOT formatted with `{:016x}`, which would require
    /// `LowerHex` (unimplemented for `str`).
    ///
    /// The stem contains only hex digits, `_` and digits — never a
    /// user-supplied name, never a path separator.
    pub fn artifact_stem(&self) -> String {
        let start = self.frames.start_inclusive.max(0) as u64;
        let end = self.frames.end_exclusive.max(0) as u64;
        format!("{}_{:08}_{:08}", &self.dependency_hash[..16], start, end)
    }

    /// A short, human-comparable identifier for logs and tooltips.
    pub fn short_hash(&self) -> &str {
        &self.dependency_hash[..16.min(self.dependency_hash.len())]
    }
}

/// Compute the expected key for a chunk.
///
/// The projection must already be scoped to THIS chunk. The profile must be
/// the profile the frames will be rendered under.
pub fn expected_segment_key(
    sequence_id: &str,
    projection: &ChunkProjection,
    profile: &PreviewRenderProfile,
    renderer_build_id: &str,
) -> Result<PreviewSegmentKey, PreviewError> {
    let mut w = CanonicalWriter::with_capacity(8192);

    // Schema + renderer identity. A change in either invalidates every
    // previously baked segment, because the pixels could differ.
    w.u64(PREVIEW_CACHE_SCHEMA_VERSION as u64);
    w.str(renderer_build_id);
    w.str(&profile.codec_id);
    w.u64(profile.codec_profile_version as u64);
    w.str(&profile.encoder_args_hash);
    w.str(&profile.pixel_format);
    w.str(&profile.color_space);

    // The evaluation input.
    projection.write_canonical(&mut w)?;

    let dependency_hash = sha256_hex(w.as_slice());

    Ok(PreviewSegmentKey {
        schema_version: PREVIEW_CACHE_SCHEMA_VERSION,
        sequence_id: sequence_id.to_string(),
        frames: projection.frames,
        dependency_hash,
        profile_hash: profile.profile_hash(),
    })
}

/// A memo of computed expected keys.
///
/// The playback hot path must not compute a projection. The memo is filled
/// by the reader/status worker and read (never written) by the hot path.
#[derive(Debug, Default)]
pub struct ExpectedKeyMemo {
    entries: parking_lot::RwLock<
        std::collections::HashMap<(u64, String, FrameRange), PreviewSegmentKey>,
    >,
}

impl ExpectedKeyMemo {
    /// An empty memo.
    pub fn new() -> Self {
        Self::default()
    }

    /// The expected key for a chunk, if it has been computed.
    pub fn get(
        &self,
        snapshot_revision: u64,
        profile_hash: &str,
        frames: FrameRange,
    ) -> Option<PreviewSegmentKey> {
        self.entries
            .read()
            .get(&(snapshot_revision, profile_hash.to_string(), frames))
            .cloned()
    }

    /// Record an expected key.
    pub fn insert(
        &self,
        snapshot_revision: u64,
        profile_hash: &str,
        frames: FrameRange,
        key: PreviewSegmentKey,
    ) {
        self.entries
            .write()
            .insert((snapshot_revision, profile_hash.to_string(), frames), key);
    }

    /// Drop every entry recorded against a superseded snapshot revision.
    ///
    /// Called when the project changes, so a stale key can never be served.
    pub fn retain_revision(&self, snapshot_revision: u64) {
        self.entries
            .write()
            .retain(|(revision, _, _), _| *revision == snapshot_revision);
    }

    /// Drop every entry.
    pub fn clear(&self) {
        self.entries.write().clear();
    }

    /// The number of memoized keys.
    pub fn len(&self) -> usize {
        self.entries.read().len()
    }

    /// True when nothing is memoized.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_stem_is_hex_and_numbers_only() {
        let key = PreviewSegmentKey {
            schema_version: 1,
            sequence_id: "seq/../../evil".into(),
            frames: FrameRange::new(10, 70),
            dependency_hash: "0123456789abcdef0123456789abcdef".into(),
            profile_hash: "ff".into(),
        };
        let stem = key.artifact_stem();
        assert_eq!(stem, "0123456789abcdef_00000010_00000070");
        assert!(
            stem.chars().all(|c| c.is_ascii_hexdigit() || c == '_'),
            "the stem must contain only hex digits and underscores: {stem}"
        );
        assert!(!stem.contains('/'));
        assert!(!stem.contains('\\'));
    }

    #[test]
    fn artifact_stem_never_contains_the_sequence_id() {
        // The sequence id may contain path separators; it must never reach
        // the filename.
        let key = PreviewSegmentKey {
            schema_version: 1,
            sequence_id: "../../etc/passwd".into(),
            frames: FrameRange::new(0, 1),
            dependency_hash: "abcdef0123456789abcdef0123456789".into(),
            profile_hash: "ff".into(),
        };
        assert!(!key.artifact_stem().contains("passwd"));
    }
}
