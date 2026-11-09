//! Garbage collection with chunk-aware reachability (Phase 5.3).
//!
//! Roots (see `gc_roots`): branch heads, detached HEAD, milestones,
//! safety refs, active leases, active transactions. All ancestry expansion
//! is strict — any unreadable or missing object aborts the pass BEFORE any
//! deletion happens. A partially-read DAG can never reclassify live history.
//!
//! Chunk lifecycle:
//! - Manifests are the reachability anchor for chunked snapshots. A chunk is
//!   kept iff some manifest referencing it is reachable (or the snapshot is
//!   pinned by an active transaction/lease).
//! - Sweep order: manifests → legacy snapshots → commits → chunks. Chunks
//!   are collected last against the FULL set of manifests (including ones
//!   kept from this pass), so chunks shared with surviving snapshots are
//!   never deleted.
//! - Dry-run lists up to 128 candidate object ids with reasons and deletes
//!   nothing (including expired lease files — those are pruned only in
//!   non-dry runs, as before).

use crate::maintenance::lease::ObjectLease;
use crate::repository::Repository;
use crate::transaction::RepoLock;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const WOULD_PRUNE_CAP: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GcReport {
    pub reachable_commits: usize,
    pub reachable_snapshots: usize,
    pub reachable_chunks: usize,
    pub pruned_commits: usize,
    pub pruned_snapshots: usize,
    pub pruned_manifests: usize,
    pub pruned_chunks: usize,
    pub active_leases_protected: usize,
    pub referenced_media_assets: HashSet<String>,
    /// Objects that would be (or were) collected, "<kind>:<id>" — capped at 128.
    pub would_prune: Vec<String>,
    /// True when no deletions were performed.
    pub dry_run: bool,
}

pub fn garbage_collect(
    repo: &Repository,
    grace_period: Duration,
    dry_run: bool,
) -> io::Result<GcReport> {
    // GC refuses to run if repo lock cannot be acquired (§10.9)
    let _lock = RepoLock::acquire(&repo.root, "garbage_collect")?;

    let roots = crate::maintenance::gc_roots::collect_roots(repo, dry_run)?;

    // 2. Chunk reachability for SURVIVING snapshots — computed BEFORE any
    // deletion starts. A reachable snapshot with an unreadable/corrupt manifest
    // aborts the whole pass before a single object is deleted. (Snapshots that
    // are unreachable this pass are garbage; their manifests are not read.)
    let mut referenced_chunks = HashSet::new();
    for sid in &roots.reachable_snapshots {
        match crate::objects_chunked::manifest_chunk_hashes(&repo.root, sid) {
            Ok(hashes) => referenced_chunks.extend(hashes),
            Err(e) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("GC aborted before any deletion: surviving snapshot manifest '{sid}' unreadable: {e}"),
                ));
            }
        }
    }

    // Scan reachable snapshots for referenced media assets (read-only; failures are skipped)
    let mut referenced_media_assets = HashSet::new();
    for sid in &roots.reachable_snapshots {
        if let Ok(snapshot) = repo.read_snapshot(sid) {
            if let Ok(project) = snapshot.decode_project() {
                for clip in project.clips.values() {
                    if let Some(ref aid) = clip.asset_id {
                        referenced_media_assets.insert(aid.clone());
                    }
                }
                for ma in &project.media_assets {
                    referenced_media_assets.insert(ma.id.clone());
                }
            }
        }
    }

    let now = SystemTime::now();
    let mut would_prune: Vec<String> = Vec::new();
    let mut note = |kind: &str, id: String| {
        if would_prune.len() < WOULD_PRUNE_CAP {
            would_prune.push(format!("{kind}:{id}"));
        }
    };

    let mut report = GcReport {
        reachable_commits: roots.reachable_commits.len(),
        reachable_snapshots: roots.reachable_snapshots.len(),
        reachable_chunks: referenced_chunks.len(),
        active_leases_protected: roots.active_leases_protected,
        referenced_media_assets,
        dry_run,
        ..Default::default()
    };

    // 8a. Snapshot manifests (chunked snapshots)
    let manifests_dir = repo.root.join("objects/snapshot-manifests");
    if manifests_dir.exists() {
        for entry in fs::read_dir(&manifests_dir)? {
            let entry = entry?;
            let path = entry.path();
            if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                let sid = file_name.to_string();
                if roots.reachable_snapshots.contains(&sid) {
                    continue;
                }
                let metadata = entry.metadata()?;
                let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
                if now.duration_since(modified).unwrap_or_default() >= grace_period {
                    report.pruned_manifests += 1;
                    note("manifest", sid);
                    if !dry_run {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
    }

    // 8b. Legacy snapshots
    let snapshots_dir = repo.root.join("objects/snapshots");
    if snapshots_dir.exists() {
        for prefix in fs::read_dir(&snapshots_dir)? {
            let prefix = prefix?;
            if prefix.file_type()?.is_dir() {
                for sub_entry in fs::read_dir(prefix.path())? {
                    let sub_entry = sub_entry?;
                    let path = sub_entry.path();
                    if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                        let parent_dir = prefix.file_name().into_string().unwrap_or_default();
                        let snapshot_id = format!("{parent_dir}{file_name}");
                        if roots.reachable_snapshots.contains(&snapshot_id) {
                            continue;
                        }
                        let metadata = sub_entry.metadata()?;
                        let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
                        if now.duration_since(modified).unwrap_or_default() >= grace_period {
                            report.pruned_snapshots += 1;
                            note("snapshot", snapshot_id);
                            if !dry_run {
                                let _ = fs::remove_file(&path);
                            }
                        }
                    }
                }
            }
        }
    }

    // 8c. Commits
    let commits_dir = repo.root.join("objects/commits");
    if commits_dir.exists() {
        for prefix in fs::read_dir(&commits_dir)? {
            let prefix = prefix?;
            if prefix.file_type()?.is_dir() {
                for sub_entry in fs::read_dir(prefix.path())? {
                    let sub_entry = sub_entry?;
                    let path = sub_entry.path();
                    if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                        let parent_dir = prefix.file_name().into_string().unwrap_or_default();
                        let commit_id = format!("{parent_dir}{file_name}");
                        if roots.reachable_commits.contains(&commit_id) {
                            continue;
                        }
                        let metadata = sub_entry.metadata()?;
                        let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
                        if now.duration_since(modified).unwrap_or_default() >= grace_period {
                            report.pruned_commits += 1;
                            note("commit", commit_id);
                            if !dry_run {
                                let _ = fs::remove_file(&path);
                            }
                        }
                    }
                }
            }
        }
    }

    // 8d. Chunks — collect only those unreferenced by any SURVIVING manifest
    // (validated before any deletion above; no re-scan needed here).
    let surviving_chunks = referenced_chunks;
    let chunks_dir = repo.root.join("objects/chunks");
    if chunks_dir.exists() {
        for prefix in fs::read_dir(&chunks_dir)? {
            let prefix = prefix?;
            if prefix.file_type()?.is_dir() {
                let prefix_str = prefix.file_name().into_string().unwrap_or_default();
                for sub_entry in fs::read_dir(prefix.path())? {
                    let sub_entry = sub_entry?;
                    let path = sub_entry.path();
                    if let Some(file_name) = path.file_name().and_then(|s| s.to_str()) {
                        if let Some(suffix) = file_name.strip_suffix(".chunk") {
                            // chunks are stored as <2-char prefix dir>/<62-char rest>.chunk
                            // under the full sha-256 hash; reconstruct the full hash.
                            let full_hash = format!("{}{}", prefix_str, suffix);
                            if surviving_chunks.contains(&full_hash) {
                                continue;
                            }
                            let metadata = sub_entry.metadata()?;
                            let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
                            if now.duration_since(modified).unwrap_or_default() >= grace_period {
                                report.pruned_chunks += 1;
                                note("chunk", full_hash);
                                if !dry_run {
                                    let _ = fs::remove_file(&path);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 9. Expired lease files are pruned only in a real run
    if !dry_run {
        let lease_dir = repo.root.join("leases");
        if lease_dir.exists() {
            let now_ms = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
            if let Ok(entries) = fs::read_dir(&lease_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if let Ok(bytes) = fs::read(&path) {
                        if let Ok(lease) = serde_json::from_slice::<ObjectLease>(&bytes) {
                            if lease.expires_at <= now_ms {
                                let _ = fs::remove_file(&path);
                            }
                        }
                    }
                }
            }
        }
    }

    report.would_prune = would_prune;
    Ok(report)
}
