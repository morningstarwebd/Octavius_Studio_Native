//! Immutable version-control objects: snapshots, commits, summaries, and refs.
//!
//! Conforms to §10.2, §10.3, and §C2:
//! - Commit IDs calculated from canonical immutable commit payload bytes using SHA-256.
//! - Branch IDs and sequence numbers excluded from immutable commit payloads.
//! - Snapshot content hashes calculated from uncompressed canonical project JSON.

use crate::canonical::{sha256_hex, sort_json_value};
use flate2::read::GzEncoder;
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

pub fn compress_payload(codec: CompressionCodec, data: &[u8]) -> io::Result<Vec<u8>> {
    match codec {
        CompressionCodec::None => Ok(data.to_vec()),
        CompressionCodec::Gzip | CompressionCodec::Zstd => {
            let mut encoder = GzEncoder::new(data, Compression::default());
            let mut out = Vec::new();
            encoder.read_to_end(&mut out)?;
            Ok(out)
        }
    }
}

pub fn decompress_payload(codec: CompressionCodec, data: &[u8]) -> io::Result<Vec<u8>> {
    crate::repository::reader::decompress_bounded(
        codec,
        data,
        crate::repository::reader::MAX_DECOMPRESSED_OBJECT_BYTES,
    )
    .map_err(Into::into)
}

/// Content-addressed snapshot storage envelope (§10.2).
/// Identity is strictly `content_sha256` = SHA-256 of uncompressed canonical project bytes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SnapshotObject {
    pub format: String,
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<i64>,
    pub project_schema_version: u32,
    pub compression: CompressionCodec,
    pub uncompressed_bytes: u64,
    #[serde(alias = "uncompressed_sha256")]
    pub content_sha256: String,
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
            format: FORMAT_SNAPSHOT.to_string(), schema_version: 2,
            created_at: Some(now_ms), project_schema_version, compression: codec,
            uncompressed_bytes: canonical_bytes.len() as u64,
            content_sha256: hash_hex.to_string(), payload: compressed,
        })
    }

    pub fn new_v2(
        canonical_bytes: &[u8],
        content_sha256: &str,
        project_schema_version: u32,
        codec: CompressionCodec,
    ) -> io::Result<Self> {
        let compressed = compress_payload(codec, canonical_bytes)?;
        Ok(Self {
            format: FORMAT_SNAPSHOT.to_string(), schema_version: 2,
            created_at: None, project_schema_version, compression: codec,
            uncompressed_bytes: canonical_bytes.len() as u64,
            content_sha256: content_sha256.to_string(), payload: compressed,
        })
    }

    pub fn uncompressed_sha256(&self) -> &str {
        &self.content_sha256
    }

    pub fn decompress_content(&self) -> io::Result<Vec<u8>> {
        let uncompressed = decompress_payload(self.compression, &self.payload)?;
        if sha256_hex(&uncompressed) != self.content_sha256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Snapshot payload checksum mismatch",
            ));
        }
        Ok(uncompressed)
    }

    pub fn decode_project(&self) -> io::Result<octavius_core::model::Project> {
        let bytes = self.decompress_content()?;
        let project: octavius_core::model::Project = serde_json::from_slice(&bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        crate::relationships::validate_project_relationships(&project)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("Hydrated snapshot violates relationship closure: {}", e)))?;
        Ok(project)
    }

    pub fn verify_checksum(&self, expected_hash: &str) -> io::Result<()> {
        if self.content_sha256 != expected_hash {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Hash mismatch"));
        }
        let uncompressed = decompress_payload(self.compression, &self.payload)?;
        if sha256_hex(&uncompressed) != self.content_sha256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Payload checksum failed",
            ));
        }
        Ok(())
    }
}

/// Canonical immutable commit payload conforming to §10.2, §10.3, and §C2.
/// Excludes branch identity, repository-local sequence numbers, and self ID.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitPayload {
    pub format: String,
    pub schema_version: u32,
    pub parents: Vec<String>,
    pub snapshot_id: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub project_schema_version: u32,
    pub application_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_manifest_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_decisions_id: Option<String>,
}

impl CommitPayload {
    pub fn canonical_bytes(&self) -> io::Result<Vec<u8>> {
        let val = serde_json::to_value(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let sorted = sort_json_value(val);
        serde_json::to_vec(&sorted)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    pub fn compute_id(&self) -> io::Result<String> {
        let bytes = self.canonical_bytes()?;
        Ok(sha256_hex(&bytes))
    }
}

/// Commit object stored in `objects/commits/<hash[0..2]>/<hash[2..]>.json`.
/// Stored as canonical bytes: `SHA-256(canonical_payload_bytes) == id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommitObject {
    pub format: String,
    pub schema_version: u32,
    #[serde(default)]
    pub id: String,
    pub parents: Vec<String>,
    pub snapshot_id: String,
    #[serde(default)]
    pub sequence_number: u64,
    pub created_at: i64,
    pub message: Option<String>,
    pub author: Option<String>,
    pub project_schema_version: u32,
    pub application_version: String,
    #[serde(default)]
    pub branch_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_manifest_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_decisions_id: Option<String>,
}

impl CommitObject {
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
        let payload = CommitPayload {
            format: FORMAT_COMMIT.to_string(), schema_version: 2, parents: parents.clone(),
            snapshot_id: snapshot_id.clone(), created_at, message: message.clone(),
            author: author.clone(), project_schema_version, application_version: application_version.clone(),
            render_manifest_id: None, order_decisions_id: None,
        };
        let id = payload.compute_id().unwrap_or_default();
        Self {
            format: FORMAT_COMMIT.to_string(), schema_version: 2, id, parents, snapshot_id,
            sequence_number, created_at, message, author, project_schema_version,
            application_version, branch_id, render_manifest_id: None, order_decisions_id: None,
        }
    }

    pub fn to_payload(&self) -> CommitPayload {
        CommitPayload {
            format: FORMAT_COMMIT.to_string(), schema_version: self.schema_version,
            parents: self.parents.clone(), snapshot_id: self.snapshot_id.clone(),
            created_at: self.created_at, message: self.message.clone(), author: self.author.clone(),
            project_schema_version: self.project_schema_version,
            application_version: self.application_version.clone(),
            render_manifest_id: self.render_manifest_id.clone(),
            order_decisions_id: self.order_decisions_id.clone(),
        }
    }

    pub fn canonical_payload_bytes(&self) -> io::Result<Vec<u8>> {
        self.to_payload().canonical_bytes()
    }

    pub fn verify_checksum(&self, expected_id: &str) -> io::Result<()> {
        if self.id != expected_id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Commit ID mismatch: expected {expected_id}, found {}", self.id),
            ));
        }
        let computed = self.to_payload().compute_id()?;
        if computed != expected_id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Commit payload verification failed: expected {expected_id}, computed {computed}"),
            ));
        }
        Ok(())
    }
}

/// Lightweight commit summary stored in `metadata/summaries/<hash[0..2]>/<hash[2..]>.json`.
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BranchRef {
    pub id: String,
    pub name: String,
    pub color: String,
    pub head_commit_id: Option<String>,
    pub created_from_commit_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MilestoneRef {
    pub id: String,
    pub name: String,
    pub commit_id: String,
    pub created_at: i64,
    pub protected: bool,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReflogEntry {
    pub timestamp: i64,
    pub old_commit_id: Option<String>,
    pub new_commit_id: Option<String>,
    pub action: String,
    pub message: Option<String>,
}
