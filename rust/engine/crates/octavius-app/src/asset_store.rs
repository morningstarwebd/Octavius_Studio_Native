//! Project-owned native media storage (Phase 0).
//!
//! WHY THIS EXISTS
//! ---------------
//! The default ingest path writes browser `blob:`/OPFS references into
//! `details.src`, which the native resolver deliberately cannot open
//! (`octavius_media::resolve_media_source` returns `None` for `blob:` by
//! design). Removing the browser preview while media still lives in the
//! webview would therefore blacken the monitor. The fix is to make media
//! native *first*: every imported asset is copied into a project-owned
//! directory on disk, addressed by content hash, and `native_path` always
//! names a real file the Rust decoder can open.
//!
//! LAYOUT
//! ------
//! ```text
//! <base>/projects/project-<id>/assets/<hash16>.<ext>
//! ```
//! `base` is chosen by the host (the Tauri shell passes its app-data
//! directory); this crate only derives the project-scoped suffix. Filenames
//! are content-addressed, so re-importing identical bytes dedupes instead of
//! duplicating, and the original filename never reaches the filesystem
//! (it stays on the `MediaAsset.name` field, where the UI reads it).
//!
//! This module owns *storage*. Probing, hashing and reducer dispatch stay in
//! `media_ops` / `octavius-media`, which already own those decisions.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use octavius_media::media_hash::Sha256;

/// Unique suffix for an ingest staging file.
///
/// The old name was `pid + SystemTime nanos`. Windows' clock resolution is
/// coarse enough that two threads ingesting at the same instant could be
/// handed the same nanosecond, so the staging paths collided. That was
/// unreachable while one global media slot serialized every ingest; Item 2
/// runs audio extraction and an import concurrently, so uniqueness must be
/// guaranteed rather than probabilistic. The counter makes it exact within
/// the process; the pid still separates processes.
static INGEST_STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_staging_nonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = INGEST_STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{nanos}-{seq}")
}

/// Typed failure for project-asset storage. Every variant names the path it
/// failed on (Lock 7: never a silent black monitor, never a bare `0B` row).
#[derive(thiserror::Error, Debug)]
pub enum AssetStoreError {
    #[error("project has no usable id or name for an asset directory")]
    EmptyProjectIdentity,
    #[error("import source is not a file: {path}")]
    NotAFile { path: String },
    #[error("create directory {dir}: {error}")]
    CreateDir { dir: String, error: String },
    #[error("hash file {path}: {error}")]
    Hash { path: String, error: String },
    #[error("copy {from} to {to}: {error}")]
    Copy {
        from: String,
        to: String,
        error: String,
    },
    /// The caller's cancellation token was observed during hashing or before
    /// publication. The staging file is removed before this is returned.
    #[error("asset ingest cancelled")]
    Cancelled,
}

/// An asset now owned by the project's native storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAsset {
    /// Absolute path of the stored copy — the canonical native identity.
    pub path: PathBuf,
    /// SHA-256 of the stored bytes (hex).
    pub hash: String,
    /// Exact byte size of the stored copy.
    pub size_bytes: u64,
    /// The user's original filename, captured before content addressing
    /// rewrote it to `<hash16>.<ext>`. The panel shows this; the file on disk
    /// keeps the hash name.
    pub source_name: String,
}

/// Keep only filesystem-safe characters, capped so overlong project names
/// cannot produce absurd directory names.
fn sanitize_component(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect()
}

/// Lowercase alphanumeric extension, capped; anything unusable becomes `bin`
/// (honest "we do not know", matching `mime_for_extension`'s fallback).
fn clean_extension(file_name: &str) -> String {
    Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| {
            s.to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(8)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "bin".to_string())
}

/// The project's asset directory: `<base>/project-<id>/assets`.
///
/// Prefers the stable project id; falls back to the project name so an
/// unnamed-but-titled project still gets a deterministic directory. Fails
/// loudly when neither yields anything usable.
pub fn project_assets_dir(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
) -> Result<PathBuf, AssetStoreError> {
    let id = sanitize_component(project_id);
    let dir_name = if id.is_empty() {
        let name = sanitize_component(project_name);
        if name.is_empty() {
            return Err(AssetStoreError::EmptyProjectIdentity);
        }
        format!("project-{name}")
    } else {
        format!("project-{id}")
    };
    Ok(base_dir.join(dir_name).join("assets"))
}

/// Content-addressed destination for one asset, creating the directory.
/// Same bytes always land on the same path, so re-imports dedupe.
fn stored_destination(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    file_name: &str,
    hash: &str,
) -> Result<PathBuf, AssetStoreError> {
    let dir = project_assets_dir(base_dir, project_id, project_name)?;
    fs::create_dir_all(&dir).map_err(|e| AssetStoreError::CreateDir {
        dir: dir.to_string_lossy().into_owned(),
        error: e.to_string(),
    })?;
    let stem: &str = hash.get(..16).unwrap_or(hash);
    Ok(dir.join(format!("{stem}.{}", clean_extension(file_name))))
}

fn stored_asset_of(
    path: &Path,
    hash: String,
    source_name: &str,
) -> Result<StoredAsset, AssetStoreError> {
    let size_bytes = fs::metadata(path)
        .map(|m| m.len())
        .map_err(|e| AssetStoreError::Hash {
            path: path.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
    Ok(StoredAsset {
        path: path.to_path_buf(),
        hash,
        size_bytes,
        source_name: source_name.to_string(),
    })
}

/// One read pass that stages the bytes and hashes them at the same time.
///
/// The old ingest read the source twice (hash, then `fs::copy`). Hashing the
/// exact bytes written to the staged copy is equivalent to hashing the source
/// afterwards, provided both complete successfully — which this function
/// requires before returning. The staged file is renamed only after the
/// content-addressed destination is known.
fn copy_and_hash_staged(source: &Path, staging: &Path) -> Result<(String, u64), AssetStoreError> {
    let started = Instant::now();
    let mut input = fs::File::open(source).map_err(|e| AssetStoreError::Hash {
        path: source.to_string_lossy().into_owned(),
        error: e.to_string(),
    })?;
    let mut output = fs::File::create(staging).map_err(|e| AssetStoreError::Copy {
        from: source.to_string_lossy().into_owned(),
        to: staging.to_string_lossy().into_owned(),
        error: e.to_string(),
    })?;
    let mut hasher = Sha256::new();
    // Large chunks amortise the write syscall; 64 KiB measured slower than
    // the OS-optimised `fs::copy` path this replaces.
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = input.read(&mut buffer).map_err(|e| AssetStoreError::Hash {
            path: source.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        output
            .write_all(&buffer[..read])
            .map_err(|e| AssetStoreError::Copy {
                from: source.to_string_lossy().into_owned(),
                to: staging.to_string_lossy().into_owned(),
                error: e.to_string(),
            })?;
    }
    output
        .flush()
        .map_err(|e| AssetStoreError::Copy {
            from: source.to_string_lossy().into_owned(),
            to: staging.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
    drop(output);
    Ok((
        hasher.hex_digest(),
        started.elapsed().as_micros() as u64,
    ))
}

/// Copy an on-disk source into project-owned storage.
///
/// The source is read once: bytes are staged and hashed in the same pass.
/// When identical bytes are already stored the staged copy is discarded and
/// the existing path is returned (dedupe, not a second file). The returned
/// path is what `MediaAsset.native_path` must carry.
pub fn ingest_media_file(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    source: &Path,
) -> Result<StoredAsset, AssetStoreError> {
    let file_name = source
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("asset");
    ingest_media_file_as(base_dir, project_id, project_name, source, file_name)
}

/// [`ingest_media_file`] with an explicit display name for the stored copy.
///
/// The blob-ingest path stages bytes in `<upload_id>.part`, which has no
/// usable extension: deriving the stored name from the staging path produced
/// `<hash>.part` with `mime=application/octet-stream`, so the webview and
/// every extension-keyed consumer saw a mystery file. The staged bytes are
/// identical to the user's file, so the ORIGINAL filename supplies the
/// extension hint (and `source_name`); only the directory + stem stay
/// content-addressed.
/// Observational timing for one media ingest. Returned alongside the stored
/// asset by [`ingest_media_file_as_timed`] so the shell can record Stage A
/// measurements through the shared `perf()` registry. No behavior changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IngestTiming {
    /// Source hash time, microseconds. In the streamed copy path the hash is
    /// computed while bytes are staged, so this field is zero and `copy_us`
    /// carries the combined wall time (no double counting).
    pub hash_us: u64,
    /// Staged copy into content-addressed storage, microseconds. On a dedupe
    /// hit this is still the streaming pass because the hash is not known
    /// until the source has been read.
    pub copy_us: u64,
    /// Deduplication outcome code (0 miss, 1 hit, 2 re-staged).
    pub dedupe_code: u8,
    /// Source file size in bytes.
    pub bytes: u64,
}

pub fn ingest_media_file_as(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    source: &Path,
    file_name: &str,
) -> Result<StoredAsset, AssetStoreError> {
    ingest_media_file_as_timed(base_dir, project_id, project_name, source, file_name)
        .map(|(asset, _timing)| asset)
}

/// [`ingest_media_file_as`] with an observational timing record returned.
/// The source is read once: the staged copy and its SHA-256 are produced in
/// the same pass, then the staged file is published at its content-addressed
/// destination (or discarded on a dedupe hit).
pub fn ingest_media_file_as_timed(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    source: &Path,
    file_name: &str,
) -> Result<(StoredAsset, IngestTiming), AssetStoreError> {
    let mut timing = IngestTiming::default();
    if !source.is_file() {
        return Err(AssetStoreError::NotAFile {
            path: source.to_string_lossy().into_owned(),
        });
    }
    let source_len = fs::metadata(source).map(|m| m.len()).unwrap_or(0);
    timing.bytes = source_len;
    let file_name = if file_name.is_empty() {
        source
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("asset")
    } else {
        file_name
    };
    let dir = project_assets_dir(base_dir, project_id, project_name)?;
    fs::create_dir_all(&dir).map_err(|e| AssetStoreError::CreateDir {
        dir: dir.to_string_lossy().into_owned(),
        error: e.to_string(),
    })?;
    let nonce = next_staging_nonce();
    let staging = dir.join(format!(".ingest-{}-{nonce}.part", std::process::id()));

    let (hash, streamed_us) = match copy_and_hash_staged(source, &staging) {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_file(&staging);
            return Err(error);
        }
    };
    // The hash is folded into this single streaming pass; recording it twice
    // would make Stage A totals larger than the wall-clock import.
    timing.hash_us = 0;
    timing.copy_us = streamed_us;

    let dest = match stored_destination(base_dir, project_id, project_name, file_name, &hash) {
        Ok(path) => path,
        Err(error) => {
            let _ = fs::remove_file(&staging);
            return Err(error);
        }
    };
    // Integrity, not just size: verify the existing destination actually hashes
    // to the bytes we just staged. A same-length corrupt or truncated earlier
    // copy must be restaged, never trusted as a completed asset.
    let dest_exists = fs::metadata(&dest).map(|m| m.is_file()).unwrap_or(false);
    let dest_intact = dest_exists && staging::destination_matches(&dest, &hash, source_len);
    let need_copy = !dest_intact;
    timing.dedupe_code = if !need_copy {
        1 // hit
    } else if dest_exists {
        2 // restaged corrupt/truncated copy
    } else {
        0 // miss
    };

    if !need_copy {
        let _ = fs::remove_file(&staging);
    } else {
        if dest_exists {
            let _ = fs::remove_file(&dest);
        }
        if let Err(error) = fs::rename(&staging, &dest) {
            let _ = fs::remove_file(&staging);
            return Err(AssetStoreError::Copy {
                from: source.to_string_lossy().into_owned(),
                to: dest.to_string_lossy().into_owned(),
                error: error.to_string(),
            });
        }
        let copied_len = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        if copied_len != source_len {
            let _ = fs::remove_file(&dest);
            return Err(AssetStoreError::Copy {
                from: source.to_string_lossy().into_owned(),
                to: dest.to_string_lossy().into_owned(),
                error: format!(
                    "staged copy is {copied_len} bytes, source is {source_len} bytes — refusing to register a truncated asset"
                ),
            });
        }
    }
    Ok((stored_asset_of(&dest, hash, file_name)?, timing))
}

mod staging;
pub use staging::{
    allocate_ingest_staging, publish_staged_file_timed, sweep_abandoned_staging,
    StagingSweepReport,
};

#[cfg(test)]
mod tests;
