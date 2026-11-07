//! History manipulation: Restore, Rollback, Cherry-pick, and Revert (§10.1, §10.8).

use crate::merge::{three_way_merge, MergeResult};
use crate::operations::save::{save_version, SaveVersionResult};
use crate::repository::Repository;
use crate::transaction::{RepoLock, TransactionManager, TransactionType};
use octavius_core::model::Project;
use std::fs;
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

    // Create safety reference before moving pointer backwards
    let safety_dir = repo.root.join("refs").join("safety");
    let _ = fs::create_dir_all(&safety_dir);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let safety_file = safety_dir.join(format!("rollback_{branch_id}_{now}.txt"));
    let _ = octavius_format::atomic_write(&safety_file, current_head.as_bytes());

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

/// Brings a single change from `source_commit_id` over to the active branch (Cherry-pick).
pub fn cherry_pick(repo: &Repository, source_commit_id: &str) -> io::Result<SaveVersionResult> {
    let active_branch = repo.get_head_branch()?;
    let our_head_id = active_branch.head_commit_id.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Active branch has no commits to cherry-pick onto",
        )
    })?;

    let source_commit = repo.read_commit(source_commit_id)?;
    if source_commit.parents.len() > 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Cannot cherry-pick merge commit '{}': multi-parent commits require explicit mainline parent specification (-m 1)",
                source_commit_id
            ),
        ));
    }
    let source_parent_id = source_commit.parents.first().cloned();

    let base_proj = if let Some(ref pid) = source_parent_id {
        repo.read_snapshot(&repo.read_commit(pid)?.snapshot_id)?
            .decode_project()?
    } else {
        octavius_core::model::create_empty_project("Empty")
    };

    let source_proj = repo
        .read_snapshot(&source_commit.snapshot_id)?
        .decode_project()?;

    let our_proj = repo
        .read_snapshot(&repo.read_commit(&our_head_id)?.snapshot_id)?
        .decode_project()?;

    let merge_res = three_way_merge(&base_proj, &our_proj, &source_proj);
    match merge_res {
        MergeResult::Clean { merged_project } => {
            let msg = format!(
                "Brought over changes from Version {} ({})",
                source_commit.sequence_number,
                &source_commit_id[..8.min(source_commit_id.len())]
            );
            save_version(repo, &merged_project, Some(msg), None, None)
        }
        MergeResult::Conflicted { .. } => Err(io::Error::other(
            "Cherry-pick has conflicting changes that cannot be automatically applied",
        )),
    }
}

/// Undoes the changes introduced by `commit_id` by inverting the diff against its parent.
pub fn revert_commit(repo: &Repository, commit_id: &str) -> io::Result<SaveVersionResult> {
    let target_commit = repo.read_commit(commit_id)?;
    if target_commit.parents.len() > 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Cannot revert merge commit '{}': multi-parent commits require explicit mainline parent specification (-m 1)",
                commit_id
            ),
        ));
    }
    let parent_id = target_commit.parents.first().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Cannot revert initial commit (no parent)",
        )
    })?;

    let base_proj = repo
        .read_snapshot(&target_commit.snapshot_id)?
        .decode_project()?;

    let reverted_target = repo
        .read_snapshot(&repo.read_commit(parent_id)?.snapshot_id)?
        .decode_project()?;

    let active_branch = repo.get_head_branch()?;
    let our_head_id = active_branch.head_commit_id.unwrap_or_default();
    let our_proj = repo
        .read_snapshot(&repo.read_commit(&our_head_id)?.snapshot_id)?
        .decode_project()?;

    // Merge: Base is target_commit, Ours is current state, Theirs is parent (reverted target)
    let merge_res = three_way_merge(&base_proj, &our_proj, &reverted_target);
    match merge_res {
        MergeResult::Clean { merged_project } => {
            let msg = format!(
                "Reverted Version {} ({})",
                target_commit.sequence_number,
                &commit_id[..8.min(commit_id.len())]
            );
            save_version(repo, &merged_project, Some(msg), None, None)
        }
        MergeResult::Conflicted { .. } => Err(io::Error::other(
            "Revert has conflicts with subsequent edits",
        )),
    }
}
