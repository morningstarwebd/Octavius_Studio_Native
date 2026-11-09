//! History manipulation: Restore and Rollback (§10.1, §10.8).
//!
//! Phase 4 note: `cherry_pick` and `revert_commit` were re-implemented in
//! `operations::delta_apply` (typed conflicts, resolution support, ancestry
//! guards, first-parent multi-parent handling, staleness guards, dedicated
//! TransactionTypes). The blind snapshot-op versions were removed by
//! documented Phase 4 decision.

use crate::operations::save::save_version;
use crate::repository::{refs_manifest::{RefsManifest, SafetyRef}, Repository};
use crate::transaction::{RepoLock, TransactionManager, TransactionType};
use octavius_core::model::Project;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

/// Restores project state from a previous version.
/// If `create_new_version` is true, automatically appends a new forward version on the
/// active branch line ("Restored from Version X") to maintain clean append-only history.
pub fn restore_version(
    repo: &Repository,
    commit_id: &str,
    create_new_version: bool,
) -> io::Result<Project> {
    let _lock = RepoLock::acquire(&repo.root, "restore_version")?;
    TransactionManager::check_recovery_required(&repo.root)?;
    let target_commit = repo.read_commit(commit_id)?;
    let snapshot = repo.read_snapshot(&target_commit.snapshot_id)?;
    let project = snapshot.decode_project()?;

    if create_new_version {
        drop(_lock);
        let msg = format!(
            "Restored from Version {} ({})",
            target_commit.sequence_number,
            &commit_id[..8.min(commit_id.len())]
        );
        let _ = save_version(repo, &project, Some(msg), None, None)?;
    } else {
        let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        if working_file.exists() {
            if let Ok((canonical_bytes, _)) = crate::canonical::canonicalize_project(&project) {
                let _ = octavius_format::atomic_write(&working_file, &canonical_bytes);
            }
        }
    }

    Ok(project)
}

/// Moves a branch pointer backwards with an automatic safety reference.
pub fn rollback_branch(
    repo: &Repository,
    branch_id: &str,
    target_commit_id: &str,
) -> io::Result<Project> {
    let _lock = RepoLock::acquire(&repo.root, "rollback_branch")?;
    TransactionManager::check_recovery_required(&repo.root)?;

    let branch = repo.get_branch(branch_id)?;
    let current_head = branch.head_commit_id.clone().unwrap_or_default();

    let tx = TransactionManager::begin(
        repo,
        TransactionType::RollbackBranch,
        serde_json::json!({
            "branch_id": branch_id,
            "target_commit_id": target_commit_id,
        }),
    )?;

    // Register the safety reference in the authoritative manifest before any
    // projection synchronization runs (§10.1, §10.6). Replacing it with a raw,
    // unregistered refs/safety file meant the next manifest save removed it.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let safety_id = format!("rollback_{}_{}", branch_id, now);
    {
        let mut manifest = RefsManifest::load(&repo.root)?;
        let old_gen = manifest.generation;
        manifest.generation += 1;
        manifest.safety.insert(
            safety_id.clone(),
            SafetyRef {
                commit: current_head.clone(),
                reason: format!("branch_rollback:{}", branch_id),
                created_at: now,
                expires_at: None,
            },
        );
        manifest.save(&repo.root, Some(old_gen))?;
    }

    // Update branch HEAD
    repo.update_branch_head(branch_id, target_commit_id, "rollback", Some("Rollback branch"))?;

    let target_commit = repo.read_commit(target_commit_id)?;
    let snapshot = repo.read_snapshot(&target_commit.snapshot_id)?;
    let project = snapshot.decode_project()?;

    let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
    if working_file.exists() {
        if let Ok((canonical_bytes, _)) = crate::canonical::canonicalize_project(&project) {
            let _ = octavius_format::atomic_write(&working_file, &canonical_bytes);
        }
    }

    TransactionManager::commit(
        repo,
        tx,
        Some(branch_id.to_string()),
        Some(target_commit_id.to_string()),
        None,
    )?;

    Ok(project)
}

