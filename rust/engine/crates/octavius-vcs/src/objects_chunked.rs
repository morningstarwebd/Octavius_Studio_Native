//! Chunked snapshot storage (Phase 5.1).
//!
//! Snapshots are stored as content-addressed chunks — one per top-level
//! `project` key — plus a manifest keyed by the SAME hash that identifies the
//! legacy single-payload SnapshotObject. Commit references (`snapshot_id`)
//! are unchanged; historical legacy snapshots stay readable forever.
//!
//! Chunking is an OPTIMIZATION with the legacy format as the invariant:
//! - Writer order: chunks (fsync) → manifest (fsync) last. Crash before the
//!   manifest = snapshot does not exist for readers (same atomicity model
//!   as the legacy single-payload path).
//! - Reconstruction is verified end-to-end: every chunk is hash-checked,
//!   the shared reassembly algorithm must reproduce the exact canonical
//!   bytes (sha256 == snapshot hash). Any drift → typed error, publication
//!   is refused, nothing is replaced.
//! - If the chunk builder cannot build → legacy fallback writes the
//!   pre-5.1 single-payload object. Chunking never fails a save.

use crate::canonical::{sha256_hex, sort_json_value};
use crate::objects::{compress_payload, CompressionCodec, FORMAT_SNAPSHOT, SnapshotObject};
use crate::repository::reader;
use serde_json::Value;
use std::io;
use std::path::PathBuf;

pub const FORMAT_SNAPSHOT_MANIFEST: &str = "octavius.snapshot-manifest";
const MANIFEST_SCHEMA_VERSION: u32 = 1;
const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024; // 4 MiB manifest cap
const MAX_CHUNK_COMPRESSED_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB per-chunk cap

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChunkManifestEntry {
    pub key: String,
    pub sha256: String,
    pub uncompressed_bytes: u64,
    pub compressed_bytes: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotManifest {
    pub format: String,
    pub schema_version: u32,
    pub content_sha256: String,
    pub application_version: String,
    pub created_at: i64,
    pub total_uncompressed_bytes: u64,
    pub entries: Vec<ChunkManifestEntry>,
}

pub fn manifest_path(repo_root: &std::path::Path, hash: &str) -> PathBuf {
    repo_root.join(format!("objects/snapshot-manifests/{hash}.json"))
}

pub fn chunk_path(repo_root: &std::path::Path, chunk_hash: &str) -> PathBuf {
    let (prefix, rest) = chunk_hash.split_at(2.min(chunk_hash.len()));
    repo_root.join(format!("objects/chunks/{prefix}/{rest}.chunk"))
}

fn reassemble(chunks: &[(String, String, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let mut map = serde_json::Map::with_capacity(chunks.len());
    for (key, _hash, bytes) in chunks {
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("chunk JSON for '{key}' is invalid: {e}")))?;
        map.insert(key.clone(), value);
    }
    let root = sort_json_value(Value::Object(map));
    serde_json::to_vec(&root).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

struct BuiltChunk {
    key: String,
    hash: String,
    bytes: Vec<u8>,
}

fn build_chunked(
    canonical_bytes: &[u8],
    hash: &str,
    created_at: i64,
    application_version: &str,
) -> io::Result<SnapshotManifest> {
    let chunks = chunk_map(canonical_bytes)?;
    // Self-verification at build time: the reconstruction path must
    // reproduce the exact canonical bytes; any drift → caller falls back.
    let named: Vec<(String, String, Vec<u8>)> = chunks.iter().map(|c| (c.key.clone(), c.hash.clone(), c.bytes.clone())).collect();
    let reconstructed = reassemble(&named)?;
    let actual = sha256_hex(&reconstructed);
    if actual != hash || reconstructed.len() != canonical_bytes.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("chunk self-verification drifted from canonical bytes (got {actual}); refusing chunked write"),
        ));
    }

    let entries: Vec<ChunkManifestEntry> = chunks
        .iter()
        .map(|c| ChunkManifestEntry {
            key: c.key.clone(),
            sha256: c.hash.clone(),
            uncompressed_bytes: c.bytes.len() as u64,
            compressed_bytes: 0, // filled after compression below
        })
        .collect();
    let mut manifest = SnapshotManifest {
        format: FORMAT_SNAPSHOT_MANIFEST.to_string(),
        schema_version: MANIFEST_SCHEMA_VERSION,
        content_sha256: hash.to_string(),
        application_version: application_version.to_string(),
        created_at,
        total_uncompressed_bytes: entries.iter().map(|e| e.uncompressed_bytes).sum(),
        entries,
    };
    for (entry, chunk) in manifest.entries.iter_mut().zip(chunks.iter()) {
        let compressed = compress_payload(CompressionCodec::Gzip, &chunk.bytes)?;
        entry.compressed_bytes = compressed.len() as u64;
    }
    Ok(manifest)
}

fn chunk_map(canonical_bytes: &[u8]) -> io::Result<Vec<BuiltChunk>> {
    let root: Value = serde_json::from_slice(canonical_bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("canonical snapshot is not JSON: {e}")))?;
    let map = root.as_object().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "canonical snapshot root is not a JSON object")
    })?;
    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.sort();

    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        let value = &map[&key];
        let bytes = serde_json::to_vec(value)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("chunk serialize failed for '{key}': {e}")))?;
        let hash = sha256_hex(&bytes);
        out.push(BuiltChunk { key, hash, bytes });
    }
    Ok(out)
}

/// Writes chunked storage for a canonical snapshot (chunks first, manifest last).
/// Returns Ok(()) on success; on any failure the caller falls back to the
/// legacy single-payload `write_snapshot` — chunking never fails a save.
pub fn write_chunked_snapshot(
    repo_root: &std::path::Path,
    canonical_bytes: &[u8],
    hash: &str,
    created_at: i64,
    application_version: &str,
) -> io::Result<()> {
    let chunks = chunk_map(canonical_bytes)?;
    let manifest = build_chunked(canonical_bytes, hash, created_at, application_version)?;

    for chunk in &chunks {
        let path = chunk_path(repo_root, &chunk.hash);
        if path.exists() {
            continue; // same content-addressed identity — no rewrite
        }
        let compressed = compress_payload(CompressionCodec::Gzip, &chunk.bytes)?;
        octavius_format::atomic_write(&path, &compressed)?;
    }

    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let mpath = manifest_path(repo_root, hash);
    if !mpath.exists() {
        octavius_format::atomic_write(&mpath, &manifest_bytes)?;
    }
    Ok(())
}

/// Reads chunked storage for `hash`, returning a fully-verified synthetic
/// SnapshotObject. Returns Ok(None) when no manifest exists (legacy fallback).
pub fn read_chunked_snapshot(
    repo_root: &std::path::Path,
    hash: &str,
) -> Result<Option<SnapshotObject>, reader::ObjectReadError> {
    let mpath = manifest_path(repo_root, hash);
    if !mpath.exists() {
        return Ok(None);
    }
    let bytes = reader::read_bounded_file(&mpath, MAX_MANIFEST_BYTES)?;
    let manifest: SnapshotManifest = serde_json::from_slice(&bytes)
        .map_err(|e| reader::ObjectReadError::MalformedJson(format!("snapshot manifest unreadable: {e}")))?;

    if manifest.format != FORMAT_SNAPSHOT_MANIFEST {
        return Err(reader::ObjectReadError::MalformedJson(format!("unexpected manifest format '{}'", manifest.format)));
    }
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(reader::ObjectReadError::MalformedJson(format!("unsupported manifest schema {}", manifest.schema_version)));
    }
    if manifest.content_sha256 != hash {
        return Err(reader::ObjectReadError::IntegrityViolation {
            hash: hash.to_string(),
            expected: hash.to_string(),
            actual: manifest.content_sha256.clone(),
        });
    }
    for pair in manifest.entries.windows(2) {
        if pair[0].key >= pair[1].key {
            return Err(reader::ObjectReadError::MalformedJson("manifest entries are not strictly key-sorted".to_string()));
        }
    }

    let mut chunks = Vec::with_capacity(manifest.entries.len());
    let mut total = 0u64;
    for entry in &manifest.entries {
        let path = chunk_path(repo_root, &entry.sha256);
        let compressed = reader::read_bounded_file(&path, MAX_CHUNK_COMPRESSED_BYTES)?;
        let raw = reader::decompress_bounded(CompressionCodec::Gzip, &compressed, MAX_CHUNK_COMPRESSED_BYTES)?;
        if sha256_hex(&raw) != entry.sha256 {
            return Err(reader::ObjectReadError::IntegrityViolation {
                hash: entry.sha256.clone(),
                expected: entry.sha256.clone(),
                actual: sha256_hex(&raw),
            });
        }
        if raw.len() as u64 != entry.uncompressed_bytes {
            return Err(reader::ObjectReadError::MalformedJson(format!(
                "chunk '{}' size mismatch",
                entry.key
            )));
        }
        total += raw.len() as u64;
        chunks.push((entry.key.clone(), entry.sha256.clone(), raw));
    }
    if total != manifest.total_uncompressed_bytes {
        return Err(reader::ObjectReadError::MalformedJson(format!(
            "manifest total mismatch: {} vs {}",
            total, manifest.total_uncompressed_bytes
        )));
    }

    let reconstructed = reassemble(&chunks).map_err(|e| reader::ObjectReadError::MalformedJson(e.to_string()))?;
    let actual = sha256_hex(&reconstructed);
    if actual != hash {
        return Err(reader::ObjectReadError::IntegrityViolation {
            hash: hash.to_string(),
            expected: hash.to_string(),
            actual,
        });
    }

    Ok(Some(SnapshotObject {
        format: FORMAT_SNAPSHOT.to_string(),
        schema_version: 2,
        created_at: Some(manifest.created_at),
        project_schema_version: 1,
        compression: CompressionCodec::Gzip,
        uncompressed_bytes: reconstructed.len() as u64,
        content_sha256: hash.to_string(),
        payload: compress_payload(CompressionCodec::Gzip, &reconstructed)
            .map_err(|e| reader::ObjectReadError::MalformedJson(e.to_string()))?,
    }))
}

/// Lists chunk hashes referenced by a manifest (used by GC reachability).
pub fn manifest_chunk_hashes(
    repo_root: &std::path::Path,
    hash: &str,
) -> Result<Vec<String>, reader::ObjectReadError> {
    let mpath = manifest_path(repo_root, hash);
    if !mpath.exists() {
        return Ok(Vec::new());
    }
    let bytes = reader::read_bounded_file(&mpath, MAX_MANIFEST_BYTES)?;
    let manifest: SnapshotManifest = serde_json::from_slice(&bytes)
        .map_err(|e| reader::ObjectReadError::MalformedJson(format!("snapshot manifest unreadable: {e}")))?;
    Ok(manifest.entries.into_iter().map(|e| e.sha256).collect())
}

/// Lists chunk hashes that exist on disk (used by GC sweep).
/// Returns the full sha-256 hashes (matching `manifest_chunk_hashes`).
pub fn list_chunk_hashes(repo_root: &std::path::Path) -> io::Result<Vec<String>> {
    let dir = repo_root.join("objects/chunks");
    let mut out = Vec::new();
    let Ok(iter) = std::fs::read_dir(&dir) else { return Ok(out); };
    for entry in iter.flatten() {
        let inner = match std::fs::read_dir(entry.path()) { Ok(it) => it, Err(_) => continue };
        let prefix = match entry.file_name().into_string() { Ok(s) => s, Err(_) => continue };
        for sub in inner.flatten() {
            let name = sub.file_name().to_string_lossy().into_owned();
            if let Some(suffix) = name.strip_suffix(".chunk") {
                out.push(format!("{}{}", prefix, suffix));
            }
        }
    }
    Ok(out)
}

/// Lists snapshot hashes that have a manifest on disk (used by GC sweep).
pub fn list_manifest_hashes(repo_root: &std::path::Path) -> io::Result<Vec<String>> {
    let dir = repo_root.join("objects/snapshot-manifests");
    let mut out = Vec::new();
    let Ok(iter) = std::fs::read_dir(&dir) else { return Ok(out); };
    for entry in iter.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(hash) = name.strip_suffix(".json") {
            out.push(hash.to_string());
        }
    }
    Ok(out)
}
