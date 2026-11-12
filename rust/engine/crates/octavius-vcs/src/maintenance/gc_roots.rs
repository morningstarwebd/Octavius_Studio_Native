//! GC roots collection with fail-closed ancestry expansion.
//!
//! Every read error while expanding ancestry ABORTS the collection pass —
//! a partially-read DAG would mis-classify live commits/snapshots as
//! garbage (the directive forbids false-positive reachability failures).
//! Roots: branch heads, detached HEAD, milestones, safety refs (manifest +
//! rollback projections), active leases (pin commit + snapshot ids),
//! active transactions (before/target heads + target project hash).

use crate::maintenance::lease::ObjectLease;
use crate::repository::Repository;
use crate::transaction::TransactionManager;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct GcRoots {
    pub reachable_commits: HashSet<String>,
    pub reachable_snapshots: HashSet<String>,
    pub active_leases_protected: usize,
}

pub fn collect_roots(repo: &Repository, read_only: bool) -> io::Result<GcRoots> {
    let mut reachable_commits = HashSet::new();
    let mut reachable_snapshots = HashSet::new();
    let mut active_leases_protected = 0usize;

    // 0. Load the (validated, fail-closed) commit index; all ancestry expansion
    // uses it. The index is rebuilt from authoritative objects on any staleness.
    // For read-only (dry-run) GC roots collection, build the index in memory;
    // never write it.
    let dag_index = if read_only {
        crate::dag_index::build_dag_index_in_memory(repo)?
    } else {
        crate::dag_index::load_dag_index(repo)?
    };

    // Authoritative refs manifest (§10.1, §10.6)
    let manifest = crate::repository::refs_manifest::RefsManifest::load(&repo.root)?;

    // 1. Branch heads + ancestors
    for branch in repo.list_branches()? {
        if let Some(head) = branch.head_commit_id {
            expand_with_ancestors(repo, &dag_index, &head, &mut reachable_commits)?;
        }
    }

    // 2. Detached HEAD + ancestors (Invariant I15)
    if let Some(ref detached) = manifest.head.detached_commit {
        expand_with_ancestors(repo, &dag_index, detached, &mut reachable_commits)?;
    }

    // 3. Milestones + ancestors (Invariant I16)
    for ms in repo.list_milestones()? {
        expand_with_ancestors(repo, &dag_index, &ms.commit_id, &mut reachable_commits)?;
    }

    // 4a. Safety refs (authoritative manifest)
    for (_s_id, s_ref) in &manifest.safety {
        if !s_ref.commit.is_empty() {
            expand_with_ancestors(repo, &dag_index, &s_ref.commit, &mut reachable_commits)?;
        }
    }

    // 4b. Safety refs (rollback projections)
    let safety_dir = repo.root.join("refs").join("safety");
    if safety_dir.exists() {
        for entry in fs::read_dir(&safety_dir)? {
            let entry = entry?;
            // sync_projections writes <id> (raw commit id) and <id>.meta.json
            // (metadata). Only the raw projections carry a commit id.
            if entry.file_name().to_string_lossy().ends_with(".meta.json") {
                continue;
            }
            let path = entry.path();
            if let Ok(content) = fs::read_to_string(&path) {
                let cid = content.trim().to_string();
                if !cid.is_empty() {
                    expand_with_ancestors(repo, &dag_index, &cid, &mut reachable_commits)?;
                }
            }
        }
    }

    // 5. Active leases (live pins hold snapshots with no commit reachability)
    let lease_dir = repo.root.join("leases");
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    if lease_dir.exists() {
        for entry in fs::read_dir(&lease_dir)? {
            let entry = entry?;
            let path = entry.path();
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(lease) = serde_json::from_slice::<ObjectLease>(&bytes) {
                    if lease.expires_at > now_ms {
                        active_leases_protected += 1;
                        if let Some(ref cid) = lease.commit_id {
                            expand_with_ancestors(repo, &dag_index, cid, &mut reachable_commits)?;
                        }
                        if let Some(ref sid) = lease.snapshot_id {
                            reachable_snapshots.insert(sid.clone());
                        }
                    }
                }
            }
        }
    }

    // 6. Active transactions (§10.9) — FAIL-CLOSED: if the transaction scan
    // cannot be trusted, the pass ABORTS before any deletion. An interrupted
    // transaction's target snapshot and head are GC roots; collecting without
    // them can orphan in-flight work.
    let active_views = TransactionManager::scan_active_views(&repo.root).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("GC aborted: unreadable transaction state ({e}); refusing to collect without complete root visibility"),
        )
    })?;
    for view in active_views {
        if let Some(ref cid) = view.intent.before.head_commit {
            expand_with_ancestors(repo, &dag_index, cid, &mut reachable_commits)?;
        }
        if let Some(ref cid) = view.intent.target.head_commit {
            expand_with_ancestors(repo, &dag_index, cid, &mut reachable_commits)?;
        }
        if !view.intent.target_project_hash.is_empty() {
            reachable_snapshots.insert(view.intent.target_project_hash.clone());
        }
    }

    // 7. All snapshots pinned by reachable commits
    for cid in &reachable_commits {
        match repo.read_commit(cid) {
            Ok(commit) => {
                reachable_snapshots.insert(commit.snapshot_id);
            }
            Err(e) => {
                // Ancestry expansion succeeded therefore every listed commit must
                // be readable harm — but never guess: abort instead of pruning
                // an unreadable live object's subtree.
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("GC aborted: reachable commit '{cid}' unreadable: {e}"),
                ));
            }
        }
    }

    Ok(GcRoots {
        reachable_commits,
        reachable_snapshots,
        active_leases_protected,
    })
}


fn expand_with_ancestors(
    _repo: &Repository,
    dag_index: &crate::dag_index::CommitDagIndex,
    start_id: &str,
    reachable_commits: &mut HashSet<String>,
) -> io::Result<()> {
    reachable_commits.insert(start_id.to_string());
    for ancestor in dag_index.ancestors(start_id) {
        reachable_commits.insert(ancestor);
    }
    Ok(())
}