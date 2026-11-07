//! Branch operations: Create and Switch branch with fail-closed integrity (§10.1, §10.8).

use crate::canonical::canonicalize_project;
use crate::objects::BranchRef;
use crate::repository::Repository;
use crate::transaction::{RepoLock, StagingManager, TransactionManager, TransactionType};
use octavius_core::model::Project;
use std::fs;
use std::io;

/// Creates a new branch line starting from `from_commit_id` (or active HEAD).
pub fn create_branch(
    repo: &Repository,
    name: &str,
    from_commit_id: Option<String>,
    color: Option<String>,
) -> io::Result<BranchRef> {
    TransactionManager::check_recovery_required(&repo.root)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Branch name cannot be empty",
        ));
    }

    let target_commit = match from_commit_id {
        Some(cid) => Some(cid),
        None => {
            let current_branch = repo.get_head_branch()?;
            current_branch.head_commit_id
        }
    };

    repo.create_branch(name, target_commit.as_deref(), color.as_deref())
}

/// Switches the active branch line, restoring and returning that branch's HEAD `Project`.
/// Fails closed: validates target snapshot relationship closure BEFORE altering repository HEAD.
/// Refuses when working tree is dirty (§10.8).
pub fn switch_branch(repo: &Repository, target_branch_id: &str) -> io::Result<Option<Project>> {
    let _lock = RepoLock::acquire(&repo.root, "switch_branch")?;
    TransactionManager::check_recovery_required(&repo.root)?;

    // Check dirty working state against current branch HEAD
    let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
    if working_file.exists() {
        if let Ok(current_branch) = repo.get_head_branch() {
            if let Some(ref current_cid) = current_branch.head_commit_id {
                if let Ok(current_commit) = repo.read_commit(current_cid) {
                    let disk_bytes = fs::read(&working_file)?;
                    let disk_hash = crate::canonical::sha256_hex(&disk_bytes);
                    if disk_hash != current_commit.snapshot_id {
                        return Err(io::Error::new(
                            io::ErrorKind::Other,
                            "WorkingTreeDirty: working tree has uncommitted modifications; please save or discard before switching branches",
                        ));
                    }
                }
            }
        }
    }

    let branch = repo.get_branch(target_branch_id)?;

    // 1. Pre-validate target project before touching repository HEAD
    let restored_project = if let Some(ref commit_id) = branch.head_commit_id {
        let commit = repo.read_commit(commit_id)?;
        let snapshot = repo.read_snapshot(&commit.snapshot_id)?;
        // decode_project() validates relationship closure and fails closed if invalid
        let proj = snapshot.decode_project()?;
        Some(proj)
    } else {
        None
    };

    // 2. Only after target project is validated, perform atomic branch switch
    let tx = TransactionManager::begin(
        repo,
        TransactionType::SwitchBranch,
        serde_json::json!({
            "target_branch_id": target_branch_id,
        }),
    )?;

    // 3. Stage target project if restoring
    if let Some(ref proj) = restored_project {
        if working_file.exists() {
            let (canonical_bytes, snap_hash) = canonicalize_project(proj)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            let staging_path = StagingManager::write_staging(&repo.root, &tx.tx_id, &canonical_bytes, &snap_hash)?;
            let temp_path = StagingManager::working_temp_path(&working_file, &tx.tx_id);
            StagingManager::materialize_working_temp(&staging_path, &temp_path, &snap_hash)?;
            repo.set_head_branch(target_branch_id)?;
            StagingManager::atomic_swap_working_file(&temp_path, &working_file)?;
        } else {
            repo.set_head_branch(target_branch_id)?;
        }
    } else {
        repo.set_head_branch(target_branch_id)?;
    }

    TransactionManager::commit(
        repo,
        tx,
        Some(target_branch_id.to_string()),
        branch.head_commit_id,
        None,
    )?;

    Ok(restored_project)
}
