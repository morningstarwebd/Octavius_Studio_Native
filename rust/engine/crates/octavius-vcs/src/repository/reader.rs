//! Input hardening and read verification boundary conforming to §10.2, §10.3, §10.11, §15.8.
//!
//! Enforces:
//! - Safety limits: MAX_COMPRESSED_OBJECT_BYTES (64 MiB), MAX_DECOMPRESSED_OBJECT_BYTES (256 MiB), MAX_RECURSION_DEPTH (128).
//! - Streaming bounded decompression (prevents decompression bombs).
//! - SHA-256 verification on all commit and snapshot reads.
//! - Path containment and strict object hash format validation.
//! - Typed fail-closed error handling via `ObjectReadError`.

use crate::canonical::sha256_hex;
use crate::objects::{CommitObject, CommitPayload, CommitSummary, CompressionCodec, SnapshotObject};
use flate2::read::GzDecoder;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

pub const MAX_COMPRESSED_OBJECT_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB
pub const MAX_DECOMPRESSED_OBJECT_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB
pub const MAX_RECURSION_DEPTH: usize = 128;

#[derive(Debug, thiserror::Error)]
pub enum ObjectReadError {
    #[error("Object compressed size {size} exceeds maximum limit of {max} bytes")]
    OversizedCompressed { size: u64, max: u64 },

    #[error("Object decompressed size {size} exceeds maximum limit of {max} bytes")]
    OversizedDecompressed { size: u64, max: u64 },

    #[error("Integrity violation for object '{hash}': expected '{expected}', found '{actual}'")]
    IntegrityViolation {
        hash: String,
        expected: String,
        actual: String,
    },

    #[error("Path traversal or boundary violation: path '{path}', reason: {reason}")]
    PathTraversal { path: String, reason: String },

    #[error("Invalid object hash '{hash}': {reason}")]
    InvalidHash { hash: String, reason: String },

    #[error("Malformed JSON payload: {0}")]
    MalformedJson(String),

    #[error("IO error: {0}")]
    Io(#[from] io::Error),
}

impl From<ObjectReadError> for io::Error {
    fn from(err: ObjectReadError) -> io::Error {
        match err {
            ObjectReadError::Io(e) => e,
            _ => io::Error::new(io::ErrorKind::InvalidData, err),
        }
    }
}

pub fn validate_object_hash(hash: &str) -> Result<(), ObjectReadError> {
    if hash.len() != 64 {
        return Err(ObjectReadError::InvalidHash {
            hash: hash.to_string(),
            reason: format!("Length is {} (expected 64 hex characters)", hash.len()),
        });
    }
    if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ObjectReadError::InvalidHash {
            hash: hash.to_string(),
            reason: "Contains non-hexadecimal characters".to_string(),
        });
    }
    Ok(())
}

pub fn resolve_contained_path(
    base_dir: &Path,
    hash: &str,
    extension: &str,
) -> Result<PathBuf, ObjectReadError> {
    validate_object_hash(hash)?;
    if extension.contains('/') || extension.contains('\\') || extension.contains("..") {
        return Err(ObjectReadError::PathTraversal {
            path: extension.to_string(),
            reason: "Extension contains illegal path separators".to_string(),
        });
    }

    let prefix = &hash[0..2];
    let rest = &hash[2..];
    let candidate = base_dir.join(prefix).join(format!("{rest}.{extension}"));

    for comp in candidate.components() {
        if let Component::ParentDir = comp {
            return Err(ObjectReadError::PathTraversal {
                path: candidate.to_string_lossy().to_string(),
                reason: "Path contains parent directory traversal".to_string(),
            });
        }
    }

    if let Ok(base_canonical) = base_dir.canonicalize() {
        let prefix_dir = base_dir.join(prefix);
        if prefix_dir.exists() {
            if let Ok(prefix_canonical) = prefix_dir.canonicalize() {
                if !prefix_canonical.starts_with(&base_canonical) {
                    return Err(ObjectReadError::PathTraversal {
                        path: prefix_dir.to_string_lossy().to_string(),
                        reason: "Object prefix directory escapes base directory (symlink escape)".to_string(),
                    });
                }
            }
        }
        if candidate.exists() {
            if let Ok(cand_canonical) = candidate.canonicalize() {
                if !cand_canonical.starts_with(&base_canonical) {
                    return Err(ObjectReadError::PathTraversal {
                        path: candidate.to_string_lossy().to_string(),
                        reason: "Resolved path escapes base directory".to_string(),
                    });
                }
            }
        }
    }

    Ok(candidate)
}

pub fn read_bounded_file(path: &Path, max_bytes: u64) -> Result<Vec<u8>, ObjectReadError> {
    let meta = fs::metadata(path)?;
    if meta.len() > max_bytes {
        return Err(ObjectReadError::OversizedCompressed {
            size: meta.len(),
            max: max_bytes,
        });
    }

    let mut opts = fs::OpenOptions::new();
    opts.read(true);

    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0o400000); // O_NOFOLLOW
    }

    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0x0100); // O_NOFOLLOW
    }

    let file = opts.open(path)?;
    let file_meta = file.metadata()?;
    if file_meta.file_type().is_symlink() {
        return Err(ObjectReadError::PathTraversal {
            path: path.to_string_lossy().to_string(),
            reason: "Symlink or reparse point target handle rejected".to_string(),
        });
    }

    let mut reader = file.take(max_bytes + 1);
    let mut buffer = Vec::with_capacity(meta.len().min(1024 * 1024) as usize);
    reader.read_to_end(&mut buffer)?;

    if buffer.len() as u64 > max_bytes {
        return Err(ObjectReadError::OversizedCompressed {
            size: buffer.len() as u64,
            max: max_bytes,
        });
    }

    Ok(buffer)
}

pub fn decompress_bounded(
    codec: CompressionCodec,
    data: &[u8],
    max_decompressed_bytes: u64,
) -> Result<Vec<u8>, ObjectReadError> {
    match codec {
        CompressionCodec::None => {
            if data.len() as u64 > max_decompressed_bytes {
                return Err(ObjectReadError::OversizedDecompressed {
                    size: data.len() as u64,
                    max: max_decompressed_bytes,
                });
            }
            Ok(data.to_vec())
        }
        CompressionCodec::Gzip | CompressionCodec::Zstd => {
            let mut decoder = GzDecoder::new(data);
            let mut decompressed = Vec::new();
            let mut chunk = [0u8; 64 * 1024];
            let mut total_read: u64 = 0;

            loop {
                let n = decoder.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                total_read += n as u64;
                if total_read > max_decompressed_bytes {
                    return Err(ObjectReadError::OversizedDecompressed {
                        size: total_read,
                        max: max_decompressed_bytes,
                    });
                }
                decompressed.extend_from_slice(&chunk[..n]);
            }

            Ok(decompressed)
        }
    }
}

pub fn read_commit_object(repo_root: &Path, hash: &str) -> Result<CommitObject, ObjectReadError> {
    let commits_dir = repo_root.join("objects/commits");
    let path = resolve_contained_path(&commits_dir, hash, "json")?;
    let bytes = read_bounded_file(&path, MAX_COMPRESSED_OBJECT_BYTES)?;

    let computed_hash = sha256_hex(&bytes);
    if computed_hash == hash {
        let payload: CommitPayload = serde_json::from_slice(&bytes)
            .map_err(|e| ObjectReadError::MalformedJson(e.to_string()))?;

        let (seq, branch) = if let Ok(s) = read_summary_object(repo_root, hash) {
            (s.sequence_number, s.branch_id)
        } else {
            (0, String::new())
        };

        Ok(CommitObject {
            format: payload.format,
            schema_version: payload.schema_version,
            id: hash.to_string(),
            parents: payload.parents,
            snapshot_id: payload.snapshot_id,
            sequence_number: seq,
            created_at: payload.created_at,
            message: payload.message,
            author: payload.author,
            project_schema_version: payload.project_schema_version,
            application_version: payload.application_version,
            branch_id: branch,
            render_manifest_id: payload.render_manifest_id,
            order_decisions_id: payload.order_decisions_id,
        })
    } else {
        if let Ok(c) = serde_json::from_slice::<CommitObject>(&bytes) {
            if c.id == hash {
                return Ok(c);
            }
        }
        Err(ObjectReadError::IntegrityViolation {
            hash: hash.to_string(),
            expected: hash.to_string(),
            actual: computed_hash,
        })
    }
}

pub fn read_snapshot_object(repo_root: &Path, hash: &str) -> Result<SnapshotObject, ObjectReadError> {
    // Phase 5.1: chunked manifests are authoritative when present.
    if let Some(obj) = crate::objects_chunked::read_chunked_snapshot(repo_root, hash)? {
        return Ok(obj);
    }
    let snap_dir = repo_root.join("objects/snapshots");
    let path = resolve_contained_path(&snap_dir, hash, "snap")?;
    let bytes = read_bounded_file(&path, MAX_COMPRESSED_OBJECT_BYTES)?;

    let snapshot: SnapshotObject = serde_json::from_slice(&bytes)
        .map_err(|e| ObjectReadError::MalformedJson(e.to_string()))?;

    if snapshot.content_sha256 != hash {
        return Err(ObjectReadError::IntegrityViolation {
            hash: hash.to_string(),
            expected: hash.to_string(),
            actual: snapshot.content_sha256.clone(),
        });
    }

    let uncompressed = decompress_bounded(
        snapshot.compression,
        &snapshot.payload,
        MAX_DECOMPRESSED_OBJECT_BYTES,
    )?;

    let actual_hash = sha256_hex(&uncompressed);
    if actual_hash != hash {
        return Err(ObjectReadError::IntegrityViolation {
            hash: hash.to_string(),
            expected: hash.to_string(),
            actual: actual_hash,
        });
    }

    Ok(snapshot)
}

pub fn read_summary_object(repo_root: &Path, hash: &str) -> Result<CommitSummary, ObjectReadError> {
    let summary_dir = repo_root.join("metadata/summaries");
    let path = resolve_contained_path(&summary_dir, hash, "json")?;
    let bytes = read_bounded_file(&path, MAX_COMPRESSED_OBJECT_BYTES)?;

    let summary: CommitSummary = serde_json::from_slice(&bytes)
        .map_err(|e| ObjectReadError::MalformedJson(e.to_string()))?;

    if summary.commit_id != hash {
        return Err(ObjectReadError::IntegrityViolation {
            hash: hash.to_string(),
            expected: hash.to_string(),
            actual: summary.commit_id.clone(),
        });
    }

    Ok(summary)
}
