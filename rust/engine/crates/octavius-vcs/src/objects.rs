//! Immutable version-control objects: snapshots, commits, summaries, and refs.
//!
//! Stores project payloads separately from compression metadata and computes
//! commit IDs content-addressably. Milestones and branch pointers remain independent
//! from immutable commit objects.

use crate::canonical::{sha256_hex, sort_json_value};
use flate2::read::{GzDecoder, GzEncoder};
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::io::{self, Read};

pub const FORMAT_SNAPSHOT: &str = "octavius.snapshot";
pub const FORMAT_COMMIT: &str = "octavius.commit";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CompressionCodec {
    None,
    #[default]
    Gzip,
    Zstd,
}

/// Compression helpers.
pub fn compress_payload(codec: CompressionCodec, data: &[u8]) -> io::Result<Vec<u8>> {
    match codec {
        CompressionCodec::None => Ok(data.to_vec()),
        CompressionCodec::Gzip => {
            let mut encoder = GzEncoder::new(data, Compression::default());
            let mut out = Vec::new();
            encoder.read_to_end(&mut out)?;
            Ok(out)
        }
        CompressionCodec::Zstd => {
            // Fallback to gzip if zstd not built-in, preserving enum tag
            compress_payload(CompressionCodec::Gzip, data)
        }
    }
}

pub fn decompress_payload(codec: CompressionCodec, data: &[u8]) -> io::Result<Vec<u8>> {
    match codec {
        CompressionCodec::None => Ok(data.to_vec()),
        CompressionCodec::Gzip | CompressionCodec::Zstd => {
            let mut decoder = GzDecoder::new(data);
            let mut out = Vec::new();
            decoder.read_to_end(&mut out)?;
            Ok(out)
        }
    }
}

/// Content-addressed snapshot object stored in `objects/snapshots/<hash[0..2]>/<hash[2..]>`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SnapshotObject {
    pub format: String,
    pub schema_version: u32,
    pub created_at: i64,
    pub project_schema_version: u32,
    pub compression: CompressionCodec,
    pub uncompressed_bytes: u64,
    pub uncompressed_sha256: String,
    /// Compressed canonical project payload bytes.
    pub payload: Vec<u8>,
}

impl SnapshotObject {
    pub fn new(
        canonical_bytes: &[u8],
        hash_hex: &str,
        project_schema_version: u32,
        now_ms: i64,
        codec: CompressionCodec,
    ) -> io::Result<Self> {
        let compressed = compress_payload(codec, canonical_bytes)?;
        Ok(Self {
            format: FORMAT_SNAPSHOT.to_string(),
            schema_version: 1,
            created_at: now_ms,
            project_schema_version,
            compression: codec,
            uncompressed_bytes: canonical_bytes.len() as u64,
            uncompressed_sha256: hash_hex.to_string(),
            payload: compressed,
        })
    }

    pub fn decompress_content(&self) -> io::Result<Vec<u8>> {
        let uncompressed = decompress_payload(self.compression, &self.payload)?;
        if sha256_hex(&uncompressed) != self.uncompressed_sha256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Snapshot payload checksum mismatch",
            ));
        }
        Ok(uncompressed)
    }

    pub fn decode_project(&self) -> io::Result<octavius_core::model::Project> {
        let bytes = self.decompress_content()?;
        serde_json::from_slice(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    pub fn verify_checksum(&self, expected_hash: &str) -> io::Result<()> {
        if self.uncompressed_sha256 != expected_hash {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Hash mismatch"));
        }
        let uncompressed = decompress_payload(self.compression, &self.payload)?;
        if sha256_hex(&uncompressed) != self.uncompressed_sha256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Payload checksum failed",
            ));
        }
        Ok(())
    }
}

/// Immutable commit object stored in `objects/commits/<hash[0..2]>/<hash[2..]>`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommitObject {
    pub format: String,
    pub schema_version: u32,
    pub id: String,
    pub parents: Vec<String>,
    pub snapshot_id: String,
    pub sequence_number: u64,
    pub created_at: i64,
    pub message: Option<String>,
    pub author: Option<String>,
    pub project_schema_version: u32,
    pub application_version: String,
    pub branch_id: String,
}

impl CommitObject {
    /// Constructs a commit and content-addressably calculates its SHA-256 commit ID.
    pub fn create(
        parents: Vec<String>,
        snapshot_id: String,
        sequence_number: u64,
        created_at: i64,
        message: Option<String>,
        author: Option<String>,
        project_schema_version: u32,
        application_version: String,
        branch_id: String,
    ) -> Self {
        let mut commit = Self {
            format: FORMAT_COMMIT.to_string(),
            schema_version: 1,
            id: String::new(),
            parents,
            snapshot_id,
            sequence_number,
            created_at,
            message,
            author,
            project_schema_version,
            application_version,
            branch_id,
        };

        let val = serde_json::to_value(&commit).unwrap_or_default();
        let sorted = sort_json_value(val);
        let bytes = serde_json::to_vec(&sorted).unwrap_or_default();
        commit.id = sha256_hex(&bytes);
        commit
    }

    pub fn verify_checksum(&self, expected_id: &str) -> io::Result<()> {
        if self.id != expected_id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Commit ID mismatch: expected {expected_id}, found {}", self.id),
            ));
        }
        Ok(())
    }
}

/// Lightweight commit summary stored in `metadata/summaries/<hash[0..2]>/<hash[2..]>.json`.
/// Loaded for graph rendering and lists without reading full snapshots.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommitSummary {
    pub commit_id: String,
    pub created_at: i64,
    pub message: Option<String>,
    pub sequence_number: u64,
    pub branch_id: String,
    pub parent_ids: Vec<String>,
    pub diff_summary: DiffSummary,
}

/// Semantic summary of changes introduced by a commit relative to its parent.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct DiffSummary {
    pub clips_added: u32,
    pub clips_removed: u32,
    pub clips_modified: u32,
    pub tracks_changed: u32,
    pub effects_changed: u32,
    pub transitions_changed: u32,
    #[serde(default)]
    pub captions_changed: u32,
    #[serde(default)]
    pub keyframes_changed: u32,
    pub descriptions: Vec<String>,
}

/// Mutable branch reference.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BranchRef {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Nullable for newly initialized repositories before first permanent save.
    pub head_commit_id: Option<String>,
    pub created_from_commit_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub archived: bool,
}

/// Independent milestone reference.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MilestoneRef {
    pub id: String,
    pub name: String,
    pub commit_id: String,
    pub created_at: i64,
    /// Explicit boolean protection against destructive resets/deletions.
    pub protected: bool,
    pub description: Option<String>,
}

/// Reflog entry for branch transition auditing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReflogEntry {
    pub timestamp: i64,
    pub old_commit_id: Option<String>,
    pub new_commit_id: Option<String>,
    pub action: String,
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_compression_and_integrity_check() {
        let payload = b"{\"clips\":{\"c1\":{\"id\":\"c1\"}}}";
        let hash = sha256_hex(payload);
        let snap = SnapshotObject::new(payload, &hash, 1, 1000, CompressionCodec::Gzip).unwrap();

        assert_eq!(snap.uncompressed_sha256, hash);
        let decompressed = snap.decompress_content().unwrap();
        assert_eq!(decompressed, payload);
    }

    #[test]
    fn commit_id_is_deterministic() {
        let c1 = CommitObject::create(
            vec!["parent1".into()],
            "snap123".into(),
            1,
            5000,
            Some("initial commit".into()),
            None,
            1,
            "0.1.0".into(),
            "main".into(),
        );
        let c2 = CommitObject::create(
            vec!["parent1".into()],
            "snap123".into(),
            1,
            5000,
            Some("initial commit".into()),
            None,
            1,
            "0.1.0".into(),
            "main".into(),
        );

        assert_eq!(c1.id, c2.id);
        assert!(!c1.id.is_empty());
    }
}
