//! The immutable chunk-status table the playback hot path reads.
//!
//! The playback path must not compute a projection, must not touch the disk
//! and must not take a lock that a writer can hold across I/O. So the
//! reader/status worker publishes an IMMUTABLE snapshot of "which chunks
//! are ready, under which key", and the hot path reads that snapshot.
//!
//! A read is one uncontended `RwLock` read plus an `Arc` clone — tens of
//! nanoseconds — and then a hash lookup.

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::key::PreviewSegmentKey;
use crate::manifest::{PreviewSegmentState, SegmentProvenance};
use crate::time::FrameRange;

/// The status of one chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkStatus {
    /// The content key the chunk currently expects.
    pub key: PreviewSegmentKey,
    /// The chunk's state.
    pub state: PreviewSegmentState,
    /// The provenance of the artifact, when there is a servable one.
    pub provenance: Option<SegmentProvenance>,
}

/// An immutable snapshot of every chunk's status.
#[derive(Debug, Clone, Default)]
pub struct ChunkStatusTable {
    /// The project snapshot revision this table was computed against.
    pub snapshot_revision: u64,
    /// The profile hash this table was computed against.
    pub profile_hash: String,
    /// The chunks, keyed by their frame range.
    pub chunks: HashMap<FrameRange, ChunkStatus>,
}

impl ChunkStatusTable {
    /// An empty table.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The status of the chunk covering `frame_index`.
    pub fn chunk_for(&self, frame_index: i64) -> Option<&ChunkStatus> {
        self.chunks
            .iter()
            .find(|(range, _)| range.contains(frame_index))
            .map(|(_, status)| status)
    }

    /// The chunk range covering `frame_index`, if any.
    pub fn range_for(&self, frame_index: i64) -> Option<FrameRange> {
        self.chunks
            .keys()
            .find(|range| range.contains(frame_index))
            .copied()
    }

    /// The number of chunks in the table.
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    /// True when the table has no chunks.
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// The number of chunks that are servable.
    pub fn ready_count(&self) -> usize {
        self.chunks
            .values()
            .filter(|status| status.state.is_servable())
            .count()
    }
}

/// A publishable holder of the current status table.
#[derive(Debug, Default)]
pub struct StatusTableHolder {
    table: RwLock<Arc<ChunkStatusTable>>,
}

impl StatusTableHolder {
    /// A holder with an empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// The current table. Cheap: an uncontended read lock and an `Arc`
    /// clone.
    pub fn load(&self) -> Arc<ChunkStatusTable> {
        self.table.read().clone()
    }

    /// Publish a new table.
    pub fn store(&self, table: ChunkStatusTable) {
        *self.table.write() = Arc::new(table);
    }

    /// Publish an empty table (used when the profile or the project
    /// changes and nothing is known yet).
    pub fn clear(&self) {
        *self.table.write() = Arc::new(ChunkStatusTable::empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(a: i64, b: i64) -> FrameRange {
        FrameRange::new(a, b)
    }

    #[test]
    fn chunk_for_finds_the_covering_chunk() {
        let mut table = ChunkStatusTable::empty();
        table.chunks.insert(
            range(0, 60),
            ChunkStatus {
                key: dummy_key(),
                state: PreviewSegmentState::Ready,
                provenance: None,
            },
        );
        table.chunks.insert(
            range(60, 120),
            ChunkStatus {
                key: dummy_key(),
                state: PreviewSegmentState::Missing,
                provenance: None,
            },
        );
        assert_eq!(
            table.chunk_for(0).map(|s| s.state),
            Some(PreviewSegmentState::Ready)
        );
        assert_eq!(
            table.chunk_for(59).map(|s| s.state),
            Some(PreviewSegmentState::Ready)
        );
        assert_eq!(
            table.chunk_for(60).map(|s| s.state),
            Some(PreviewSegmentState::Missing)
        );
    }

    #[test]
    fn a_frame_outside_every_chunk_has_no_status() {
        let table = ChunkStatusTable::empty();
        assert!(table.chunk_for(999).is_none());
    }

    fn dummy_key() -> PreviewSegmentKey {
        PreviewSegmentKey {
            schema_version: 1,
            sequence_id: "seq".into(),
            frames: range(0, 60),
            dependency_hash: "0".repeat(64),
            profile_hash: "0".repeat(64),
        }
    }
}
