//! Item 4B staging, publication and abandoned-staging recovery.
//!
//! A producer that writes the bytes itself (currently ffmpeg) fills a hidden
//! `.ingest-<pid>-<nonce>.<ext>` file inside the project assets directory and
//! hands it to [`publish_staged_file_timed`], which hashes it and renames it
//! into content-addressed storage. [`sweep_abandoned_staging`] reclaims
//! staging files whose owning process died mid-write (a hard crash) without
//! touching files still owned by a live process. See the `asset_store` module
//! docs for the overall storage model.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use octavius_media::media_hash::Sha256;

use super::{
    next_staging_nonce, project_assets_dir, stored_asset_of, stored_destination,
    AssetStoreError, IngestTiming, StoredAsset,
};

/// Is an existing content-addressed destination actually the bytes we expect?
///
/// Size equality alone is not integrity: a same-length corruption (bad disk, a
/// partially overwritten earlier publication) would otherwise be trusted and
/// returned as a dedupe hit. The destination name is the content hash, so
/// hashing the existing bytes is the only way to know they are intact. A caller
/// that sees a mismatch must restage rather than accept the file.
pub(super) fn destination_matches(
    dest: &Path,
    expected_hash: &str,
    expected_len: u64,
) -> bool {
    match fs::metadata(dest) {
        Ok(meta) if meta.is_file() && meta.len() == expected_len => {
            match octavius_media::media_hash::sha256_of_file(dest) {
                Ok(existing) => existing.eq_ignore_ascii_case(expected_hash),
                Err(_) => false,
            }
        }
        _ => false,
    }
}

/// Item 4B: reserve a unique staging path inside the project's asset directory
/// for a producer that writes the bytes itself (currently ffmpeg).
///
/// The producer fills this file, then hands it to
/// [`publish_staged_file_timed`], which hashes it and renames it into
/// content-addressed storage. The alternative — write a temp file elsewhere
/// and copy it in — costs one redundant full-file write (and a full read of
/// the temp), which is exactly what 4B removes. The name mirrors the existing
/// ingest staging (`.ingest-<pid>-<nonce>.<ext>`), so it is filesystem-
/// hidden, unique per operation, and never a content-addressed name.
pub fn allocate_ingest_staging(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    extension: &str,
) -> Result<PathBuf, AssetStoreError> {
    let dir = project_assets_dir(base_dir, project_id, project_name)?;
    fs::create_dir_all(&dir).map_err(|e| AssetStoreError::CreateDir {
        dir: dir.to_string_lossy().into_owned(),
        error: e.to_string(),
    })?;
    let ext = extension.trim_start_matches('.');
    let ext: String = ext
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect();
    let ext = if ext.is_empty() {
        "part".to_string()
    } else {
        ext
    };
    let nonce = next_staging_nonce();
    Ok(dir.join(format!(".ingest-{}-{nonce}.{ext}", std::process::id())))
}

/// Hash an already-written staging file in one streaming read, polling the
/// cancellation token between chunks so a cancelled publication stops promptly.
fn hash_staged_file(
    staging: &Path,
    cancel: &dyn Fn() -> bool,
) -> Result<(String, u64), AssetStoreError> {
    let mut input = fs::File::open(staging).map_err(|e| AssetStoreError::Hash {
        path: staging.to_string_lossy().into_owned(),
        error: e.to_string(),
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut total: u64 = 0;
    loop {
        if cancel() {
            return Err(AssetStoreError::Cancelled);
        }
        let read = input.read(&mut buffer).map_err(|e| AssetStoreError::Hash {
            path: staging.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        total += read as u64;
    }
    Ok((hasher.hex_digest(), total))
}

/// Item 4B: publish an already-written staging file into content-addressed
/// storage. The bytes were produced directly at `staging` (no redundant temp
/// copy); this hashes them, then renames them to `<hash16>.<ext>`.
///
/// Invariants preserved from [`ingest_media_file_as_timed`]:
/// * hash-before-publish — the file only appears under its content-addressed
///   name after the full read completed;
/// * dedupe — a destination of the same hash and size is reused and the
///   staging file is discarded;
/// * no partial asset is trusted — a leftover/mismatched destination is
///   removed and the fresh bytes are published in its place;
/// * cancellation — polled during hashing and before the rename; the staging
///   file is always removed on error, cancel included.
pub fn publish_staged_file_timed(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    staging: &Path,
    file_name: &str,
    cancel: &dyn Fn() -> bool,
) -> Result<(StoredAsset, IngestTiming), AssetStoreError> {
    let mut timing = IngestTiming::default();
    let source_len = match fs::metadata(staging) {
        Ok(meta) if meta.is_file() => meta.len(),
        Ok(_) => {
            return Err(AssetStoreError::NotAFile {
                path: staging.to_string_lossy().into_owned(),
            })
        }
        Err(e) => {
            return Err(AssetStoreError::Hash {
                path: staging.to_string_lossy().into_owned(),
                error: e.to_string(),
            })
        }
    };
    timing.bytes = source_len;

    let started = Instant::now();
    let (hash, _hashed_bytes) = match hash_staged_file(staging, cancel) {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_file(staging);
            return Err(error);
        }
    };
    timing.hash_us = started.elapsed().as_micros() as u64;
    timing.copy_us = 0;

    if cancel() {
        let _ = fs::remove_file(staging);
        return Err(AssetStoreError::Cancelled);
    }

    let dest = match stored_destination(base_dir, project_id, project_name, file_name, &hash) {
        Ok(path) => path,
        Err(error) => {
            let _ = fs::remove_file(staging);
            return Err(error);
        }
    };
    // Integrity, not just size: the existing destination is only a dedupe hit
    // if its bytes actually hash to the staged hash. A same-length corrupt or
    // truncated earlier publication is restaged, never trusted.
    let dest_exists = fs::metadata(&dest).map(|m| m.is_file()).unwrap_or(false);
    let dest_intact = dest_exists && destination_matches(&dest, &hash, source_len);
    let need_copy = !dest_intact;
    timing.dedupe_code = if !need_copy {
        1 // dedupe hit: identical bytes already published
    } else if dest_exists {
        2 // restaged corrupt/truncated copy
    } else {
        0 // miss
    };

    if !need_copy {
        let _ = fs::remove_file(staging);
    } else {
        if dest_exists {
            let _ = fs::remove_file(&dest);
        }
        if let Err(error) = fs::rename(staging, &dest) {
            let _ = fs::remove_file(staging);
            return Err(AssetStoreError::Copy {
                from: staging.to_string_lossy().into_owned(),
                to: dest.to_string_lossy().into_owned(),
                error: error.to_string(),
            });
        }
        let published_len = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        if published_len != source_len {
            let _ = fs::remove_file(&dest);
            return Err(AssetStoreError::Copy {
                from: staging.to_string_lossy().into_owned(),
                to: dest.to_string_lossy().into_owned(),
                error: format!(
                    "published file is {published_len} bytes, staged source is {source_len} bytes — refusing to register a truncated asset"
                ),
            });
        }
    }

    Ok((stored_asset_of(&dest, hash, file_name)?, timing))
}

/// Outcome of [`sweep_abandoned_staging`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StagingSweepReport {
    /// Abandoned staging files removed.
    pub removed: usize,
    /// Kept because another live process owns them (concurrent extraction).
    pub kept_live: usize,
    /// Kept because this process owns them (should not happen at boot).
    pub kept_self: usize,
    /// Ignored because the name is not a staging file (e.g. a content asset).
    pub skipped: usize,
    /// Abandoned but deletion failed; retried on the next boot.
    pub failed: usize,
}

/// Remove abandoned `.ingest-<pid>-<nonce>.<ext>` staging files from `dir`.
///
/// A staging file is abandoned when the process id embedded in its name is not
/// this process and that pid is no longer alive — the signature of a hard crash
/// during ingest. Files owned by a live process are kept, so a concurrent
/// extraction in another instance is never disturbed, and content-addressed
/// assets (`<hash16>.<ext>`) are never touched because they do not carry the
/// staging prefix. Unreadable names are skipped. A missing directory is not an
/// error: there is simply nothing to reclaim.
pub fn sweep_abandoned_staging(
    dir: &Path,
    is_pid_alive: &dyn Fn(u32) -> bool,
) -> StagingSweepReport {
    let mut report = StagingSweepReport::default();
    let own_pid = std::process::id();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return report,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = match path.file_name().and_then(|n| n.to_str()) {
            Some(name) => name,
            None => {
                report.skipped += 1;
                continue;
            }
        };
        let pid = match staging_owner_pid(name) {
            Some(pid) => pid,
            None => {
                report.skipped += 1;
                continue;
            }
        };
        if pid == own_pid {
            report.kept_self += 1;
            continue;
        }
        if is_pid_alive(pid) {
            report.kept_live += 1;
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => report.removed += 1,
            Err(_) => report.failed += 1,
        }
    }
    report
}

/// Parse the owning pid out of a staging name (`.ingest-<pid>-<nonce>.<ext>`).
/// Returns `None` for anything that is not a staging file.
fn staging_owner_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix(".ingest-")?;
    let (pid, _nonce) = rest.split_once('-')?;
    pid.parse::<u32>().ok()
}
