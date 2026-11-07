//! Garbage collection and media asset reachability scanning (§10.1, §10.8).

use crate::dag::CommitDag;
use crate::maintenance::lease::ObjectLease;
use crate::repository::Repository;
use crate::transaction::{RepoLock, TransactionManager};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GcReport {
    pub reachable_commits: usize,
    pub reachable_snapshots: usize,
    pub pruned_commits: usize,
    pub pruned_snapshots: usize,
    pub active_leases_protected: usize,
    pub referenced_media_assets: HashSet<String>,
}

pub fn garbage_collect(
    repo: &Repository,
    grace_period: Duration,
    dry_run: bool,
) -> io::Result<GcReport> {
    // GC refuses to run if repo lock cannot be acquired (§10.9)
    let _lock = RepoLock::acquire(&repo.root, "garbage_collect")?;

    let mut reachable_commits = HashSet::new();
    let mut reachable_snapshots = HashSet::new();
    let mut active_leases_count = 0usize;

    // Load authoritative refs manifest (§10.1, §10.6)
    let manifest = crate::repository::refs_manifest::RefsManifest::load(&repo.root)?;

    // 1. Gather all Branch heads and their ancestors
    for branch in repo.list_branches()? {
        if let Some(head) = branch.head_commit_id {
            reachable_commits.insert(head.clone());
            if let Ok(ancestors) = all_ancestors(repo, &head) {
                reachable_commits.extend(ancestors);
            }
        }
    }

    // 2. Gather detached HEAD and its ancestors (Invariant I15)
    if let Some(ref detached) = manifest.head.detached_commit {
        reachable_commits.insert(detached.clone());
        if let Ok(ancestors) = all_ancestors(repo, detached) {
            reachable_commits.extend(ancestors);
        }
    }

    // 3. Gather all Milestones and their ancestors (Invariant I16)
    for ms in repo.list_milestones()? {
        reachable_commits.insert(ms.commit_id.clone());
        if let Ok(ancestors) = all_ancestors(repo, &ms.commit_id) {
            reachable_commits.extend(ancestors);
        }
    }

    // 4. Gather Safety references (authoritative manifest + safety projections)
    for (_s_id, s_ref) in &manifest.safety {
        if !s_ref.commit.is_empty() {
            reachable_commits.insert(s_ref.commit.clone());
            if let Ok(ancestors) = all_ancestors(repo, &s_ref.commit) {
                reachable_commits.extend(ancestors);
            }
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

    // 5. Gather Active Transactions (§10.9)
    if let Ok(active_views) = TransactionManager::scan_active_views(&repo.root) {
        for view in active_views {
            if let Some(ref cid) = view.intent.before.head_commit {
                reachable_commits.insert(cid.clone());
                if let Ok(ancestors) = all_ancestors(repo, cid) {
                    reachable_commits.extend(ancestors);
                }
            }
            if let Some(ref cid) = view.intent.target.head_commit {
                reachable_commits.insert(cid.clone());
                if let Ok(ancestors) = all_ancestors(repo, cid) {
                    reachable_commits.extend(ancestors);
                }
            }
            if !view.intent.target_project_hash.is_empty() {
                reachable_snapshots.insert(view.intent.target_project_hash.clone());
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

fn all_ancestors(repo: &Repository, start_id: &str) -> io::Result<HashSet<String>> {
    let dag = CommitDag::load_from_repo(repo)?;
    Ok(dag.get_ancestors(start_id))
}
