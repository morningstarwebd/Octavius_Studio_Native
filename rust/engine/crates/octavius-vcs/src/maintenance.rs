//! Repository integrity verification and garbage collection maintenance.
//!
//! Provides:
//! - Full cryptographic verification of snapshot payloads (SHA-256)
//! - Commit DAG traversal and dangling reference checks
//! - Active operation lease management (protecting preview & background export snapshots)
//! - Safety reference protection (preserving rollback targets)
//! - Reachability-based garbage collection with unreachability grace period
//! - Media asset reference scanning across retained snapshots

use crate::dag::CommitDag;
use crate::repository::Repository;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IntegrityReport {
    pub is_healthy: bool,
    pub total_commits: usize,
    pub total_snapshots: usize,
    pub corrupt_commits: Vec<String>,
    pub corrupt_snapshots: Vec<String>,
    pub dangling_references: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GcReport {
    pub reachable_commits: usize,
    pub reachable_snapshots: usize,
    pub active_leases_protected: usize,
    pub pruned_commits: usize,
    pub pruned_snapshots: usize,
    pub referenced_media_assets: HashSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectLease {
    pub lease_id: String,
    pub commit_id: Option<String>,
    pub snapshot_id: Option<String>,
    pub purpose: String,
    pub created_at: i64,
    pub expires_at: i64,
}

pub struct VcsMaintenance;

impl VcsMaintenance {
    /// Acquires a temporary lease on a commit or snapshot (e.g. for active preview or export),
    /// preventing GC from pruning it even if detached or unreferenced.
    pub fn acquire_lease(
        repo: &Repository,
        commit_id: Option<&str>,
        snapshot_id: Option<&str>,
        purpose: &str,
        ttl_seconds: u64,
    ) -> io::Result<String> {
        let lease_dir = repo.root.join("leases");
        let _ = fs::create_dir_all(&lease_dir);

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let expires_ms = now_ms + (ttl_seconds as i64 * 1000);

        let lease_id = format!("lease_{}_{now_ms}", uuid::Uuid::new_v4().simple());
        let lease = ObjectLease {
            lease_id: lease_id.clone(),
            commit_id: commit_id.map(|s| s.to_string()),
            snapshot_id: snapshot_id.map(|s| s.to_string()),
            purpose: purpose.to_string(),
            created_at: now_ms,
            expires_at: expires_ms,
        };

        let file_path = lease_dir.join(format!("{lease_id}.json"));
        let bytes = serde_json::to_vec_pretty(&lease)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        octavius_format::atomic_write(&file_path, &bytes)?;

        Ok(lease_id)
    }

    /// Releases a previously acquired lease.
    pub fn release_lease(repo: &Repository, lease_id: &str) -> io::Result<()> {
        let file_path = repo.root.join("leases").join(format!("{lease_id}.json"));
        if file_path.exists() {
            let _ = fs::remove_file(file_path);
        }
        Ok(())
    }

    /// Verifies the cryptographic integrity of all objects and references in the repository.
    pub fn verify_integrity(repo: &Repository) -> io::Result<IntegrityReport> {
        let mut report = IntegrityReport {
            is_healthy: true,
            ..Default::default()
        };

        // 1. Verify Commits
        let commits_dir = repo.root.join("objects").join("commits");
        let mut known_commits = HashSet::new();
        if commits_dir.exists() {
            for entry in fs::read_dir(&commits_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    for sub_entry in fs::read_dir(entry.path())? {
                        let sub_entry = sub_entry?;
                        let path = sub_entry.path();
                        if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                            let parent_dir =
                                entry.file_name().into_string().unwrap_or_default();
                            let commit_id = format!("{parent_dir}{file_name}");
                            report.total_commits += 1;
                            known_commits.insert(commit_id.clone());

                            match repo.read_commit(&commit_id) {
                                Ok(commit) => {
                                    if commit.id != commit_id {
                                        report.corrupt_commits.push(commit_id);
                                        report.is_healthy = false;
                                    }
                                }
                                Err(_) => {
                                    report.corrupt_commits.push(commit_id);
                                    report.is_healthy = false;
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. Verify Snapshots
        let snapshots_dir = repo.root.join("objects").join("snapshots");
        if snapshots_dir.exists() {
            for entry in fs::read_dir(&snapshots_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    for sub_entry in fs::read_dir(entry.path())? {
                        let sub_entry = sub_entry?;
                        let path = sub_entry.path();
                        if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                            let parent_dir =
                                entry.file_name().into_string().unwrap_or_default();
                            let snapshot_id = format!("{parent_dir}{file_name}");
                            report.total_snapshots += 1;

                            match repo.read_snapshot(&snapshot_id) {
                                Ok(snapshot) => {
                                    if snapshot.verify_checksum(&snapshot_id).is_err() {
                                        report.corrupt_snapshots.push(snapshot_id);
                                        report.is_healthy = false;
                                    }
                                }
                                Err(_) => {
                                    report.corrupt_snapshots.push(snapshot_id);
                                    report.is_healthy = false;
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Verify Branch References
        for branch in repo.list_branches()? {
            if let Some(head) = branch.head_commit_id {
                if !known_commits.contains(&head) {
                    report.dangling_references.push(format!(
                        "Branch '{}' points to missing commit '{head}'",
                        branch.name
                    ));
                    report.is_healthy = false;
                }
            }
        }

        // 4. Verify Milestones
        for ms in repo.list_milestones()? {
            if !known_commits.contains(&ms.commit_id) {
                report.dangling_references.push(format!(
                    "Milestone '{}' points to missing commit '{}'",
                    ms.name, ms.commit_id
                ));
                report.is_healthy = false;
            }
        }

        Ok(report)
    }

    /// Garbage collects unreachable commits and snapshots older than `grace_period`.
    /// Respects active leases, safety references, and active transactions.
    /// Also scans all retained snapshots for referenced media asset IDs.
    pub fn garbage_collect(
        repo: &Repository,
        grace_period: Duration,
        dry_run: bool,
    ) -> io::Result<GcReport> {
        let mut reachable_commits = HashSet::new();
        let mut reachable_snapshots = HashSet::new();
        let mut active_leases_count = 0usize;

        // 1. Gather all Branch heads and their ancestors
        for branch in repo.list_branches()? {
            if let Some(head) = branch.head_commit_id {
                reachable_commits.insert(head.clone());
                if let Ok(ancestors) = all_ancestors(repo, &head) {
                    reachable_commits.extend(ancestors);
                }
            }
        }

        // 2. Gather all Milestones and their ancestors
        for ms in repo.list_milestones()? {
            reachable_commits.insert(ms.commit_id.clone());
            if let Ok(ancestors) = all_ancestors(repo, &ms.commit_id) {
                reachable_commits.extend(ancestors);
            }
        }

        // 3. Gather Safety references (from rollbacks)
        let safety_dir = repo.root.join("refs").join("safety");
        if safety_dir.exists() {
            if let Ok(entries) = fs::read_dir(&safety_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if let Ok(content) = fs::read_to_string(entry.path()) {
                        let cid = content.trim().to_string();
                        if !cid.is_empty() {
                            reachable_commits.insert(cid.clone());
                            if let Ok(ancestors) = all_ancestors(repo, &cid) {
                                reachable_commits.extend(ancestors);
                            }
                        }
                    }
                }
            }
        }

        // 4. Gather Active Leases (for active previews and background exports)
        let lease_dir = repo.root.join("leases");
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        if lease_dir.exists() {
            if let Ok(entries) = fs::read_dir(&lease_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if let Ok(bytes) = fs::read(&path) {
                        if let Ok(lease) = serde_json::from_slice::<ObjectLease>(&bytes) {
                            if lease.expires_at > now_ms {
                                active_leases_count += 1;
                                if let Some(ref cid) = lease.commit_id {
                                    reachable_commits.insert(cid.clone());
                                    if let Ok(ancestors) = all_ancestors(repo, cid) {
                                        reachable_commits.extend(ancestors);
                                    }
                                }
                                if let Some(ref sid) = lease.snapshot_id {
                                    reachable_snapshots.insert(sid.clone());
                                }
                            } else if !dry_run {
                                // Prune expired lease file
                                let _ = fs::remove_file(&path);
                            }
                        }
                    }
                }
            }
        }

        // 5. Gather Active Transactions
        let tx_dir = repo.root.join("transactions");
        if tx_dir.exists() {
            if let Ok(entries) = fs::read_dir(&tx_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if let Ok(bytes) = fs::read(entry.path()) {
                        if let Ok(tx_val) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                            if let Some(cid) = tx_val.get("head_commit_id").and_then(|v| v.as_str()) {
                                reachable_commits.insert(cid.to_string());
                            }
                            if let Some(sid) = tx_val.get("snapshot_id").and_then(|v| v.as_str()) {
                                reachable_snapshots.insert(sid.to_string());
                            }
                        }
                    }
                }
            }
        }

        // 6. Gather all snapshots referenced by reachable commits
        for cid in &reachable_commits {
            if let Ok(commit) = repo.read_commit(cid) {
                reachable_snapshots.insert(commit.snapshot_id);
            }
        }

        // 7. Scan all reachable snapshots for referenced media assets
        let mut referenced_media_assets = HashSet::new();
        for sid in &reachable_snapshots {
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

        let mut report = GcReport {
            reachable_commits: reachable_commits.len(),
            reachable_snapshots: reachable_snapshots.len(),
            active_leases_protected: active_leases_count,
            referenced_media_assets,
            ..Default::default()
        };

        let now = SystemTime::now();

        // 8. Check and prune unreachable commits older than grace period
        let commits_dir = repo.root.join("objects").join("commits");
        if commits_dir.exists() {
            for entry in fs::read_dir(&commits_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    for sub_entry in fs::read_dir(entry.path())? {
                        let sub_entry = sub_entry?;
                        let path = sub_entry.path();
                        if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                            let parent_dir =
                                entry.file_name().into_string().unwrap_or_default();
                            let commit_id = format!("{parent_dir}{file_name}");

                            if !reachable_commits.contains(&commit_id) {
                                let metadata = sub_entry.metadata()?;
                                let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
                                if now.duration_since(modified).unwrap_or_default() >= grace_period
                                {
                                    report.pruned_commits += 1;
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

        // 9. Check and prune unreachable snapshots older than grace period
        let snapshots_dir = repo.root.join("objects").join("snapshots");
        if snapshots_dir.exists() {
            for entry in fs::read_dir(&snapshots_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    for sub_entry in fs::read_dir(entry.path())? {
                        let sub_entry = sub_entry?;
                        let path = sub_entry.path();
                        if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                            let parent_dir =
                                entry.file_name().into_string().unwrap_or_default();
                            let snapshot_id = format!("{parent_dir}{file_name}");

                            if !reachable_snapshots.contains(&snapshot_id) {
                                let metadata = sub_entry.metadata()?;
                                let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
                                if now.duration_since(modified).unwrap_or_default() >= grace_period
                                {
                                    report.pruned_snapshots += 1;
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

        Ok(report)
    }
}

fn all_ancestors(repo: &Repository, start_id: &str) -> io::Result<HashSet<String>> {
    let dag = CommitDag::load_from_repo(repo)?;
    Ok(dag.get_ancestors(start_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operations::VcsOperations;
    use octavius_core::fixtures::create_test_project;
    use tempfile::tempdir;

    #[test]
    fn repository_integrity_verification() {
        let dir = tempdir().unwrap();
        let repo = Repository::open_or_init(dir.path(), "test_proj").unwrap();

        let p1 = create_test_project("int_test");
        let _ = VcsOperations::save_version(&repo, &p1, Some("v1".into()), None, None).unwrap();

        let report = VcsMaintenance::verify_integrity(&repo).unwrap();
        assert!(report.is_healthy);
        assert_eq!(report.total_commits, 1);
        assert_eq!(report.total_snapshots, 1);
        assert!(report.corrupt_commits.is_empty());
        assert!(report.corrupt_snapshots.is_empty());
    }

    #[test]
    fn garbage_collection_with_active_leases_and_media_scanning() {
        let dir = tempdir().unwrap();
        let repo = Repository::open_or_init(dir.path(), "test_gc").unwrap();

        let mut p1 = create_test_project("gc_test");
        p1.clips.get_mut("clip-video-interview-1").unwrap().asset_id =
            Some("asset-interview-raw".to_string());
        let res1 = VcsOperations::save_version(&repo, &p1, Some("v1".into()), None, None).unwrap();

        // Acquire lease on snapshot
        let lease_id = VcsMaintenance::acquire_lease(
            &repo,
            Some(&res1.commit_id),
            None,
            "Historical Background Export",
            300,
        )
        .unwrap();

        let gc = VcsMaintenance::garbage_collect(&repo, Duration::from_secs(0), false).unwrap();
        assert_eq!(gc.active_leases_protected, 1);
        assert!(gc.reachable_commits > 0);
        assert!(gc.reachable_snapshots > 0);
        // Verify media asset was scanned from retained snapshot
        assert!(gc.referenced_media_assets.contains("asset-interview-raw"));

        // Release lease
        VcsMaintenance::release_lease(&repo, &lease_id).unwrap();
    }
}
