//! Garbage collection for staging and unreferenced version directories.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::error::{MaskError, MaskResult};

/// Remove staging temp directories older than `older_than`. Called at worker
/// start so a crash never accumulates `.part`-style debris.
pub fn sweep_stale_staging(temp_root: &Path, older_than: Duration) -> MaskResult<usize> {
    let entries = match fs::read_dir(temp_root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(MaskError::Io(e)),
    };
    let now = SystemTime::now();
    let mut removed = 0;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let age = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .unwrap_or_default();
        if age >= older_than {
            fs::remove_dir_all(&path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Every `(set_id, version)` a live project or in-flight export reads.
///
/// Per-version, not per-set: an export that claimed v1 must stay protected
/// while the live project has already moved to v2.
pub type MatteVersionRefs = HashSet<(String, u32)>;

/// Garbage-collect version directories that no current project/job references.
///
/// Never called by staging. A caller must pass the union of versions referenced
/// by the live project AND every queued/running export; only versions absent
/// from that set and untouched for `min_age` are removed.
pub fn gc_unreferenced_versions(
    assets_root: &Path,
    referenced: &MatteVersionRefs,
    min_age: Duration,
) -> MaskResult<Vec<PathBuf>> {
    let now = SystemTime::now();
    let mut removed = Vec::new();
    let entries = match fs::read_dir(assets_root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(removed),
        Err(e) => return Err(MaskError::Io(e)),
    };
    for entry in entries {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        let set_id = entry.file_name().to_string_lossy().into_owned();
        let version_entries = match fs::read_dir(entry.path()) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for version_entry in version_entries {
            let version_entry = version_entry?;
            let path = version_entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = version_entry.file_name().to_string_lossy().into_owned();
            let Some(version) = name
                .strip_prefix('v')
                .and_then(|v| v.parse::<u32>().ok())
            else {
                continue;
            };
            if referenced.contains(&(set_id.clone(), version)) {
                continue;
            }
            let age = version_entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| now.duration_since(t).ok())
                .unwrap_or_default();
            if age >= min_age {
                fs::remove_dir_all(&path)?;
                removed.push(path);
            }
        }
    }
    Ok(removed)
}
