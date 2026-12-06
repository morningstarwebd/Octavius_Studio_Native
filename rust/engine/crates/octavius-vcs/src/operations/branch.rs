//! Branch operations: Create and Switch branch with fail-closed integrity (Â§10.1, Â§10.8).

use crate::canonical::canonicalize_project;
use crate::objects::BranchRef;
use crate::repository::Repository;
use crate::transaction::{RepoLock, TransactionManager, TransactionType};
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
    let _lock = RepoLock::acquire(&repo.root, "create_branch")?;
    TransactionManager::check_recovery_required(&repo.root)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Branch name cannot be empty",
        ));
    }

    let target_commit = match from_commit_id {
        Some(cid) => {
            if !super::is_64_hex(&cid) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Branch base '{cid}' is not a 64-character hex commit id"),
                ));
            }
            // Existence and readability must be proven before publication.
            repo.read_commit(&cid).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Branch base '{cid}' does not identify a readable commit: {e}"),
                )
            })?;
            Some(cid)
        }
        None => {
            let current_branch = repo.get_head_branch()?;
            current_branch.head_commit_id
        }
    };

    // create_branch owns a single transaction end-to-end (begin, publish with evidence, commit).
    // No nested transaction wrapper — double journaling wedged the outer transaction whenever the
    // inner publication succeeded and the outer commit failed.
    repo.create_branch(name, target_commit.as_deref(), color.as_deref())
}

/// Switches the active branch line, restoring and returning that branch's HEAD `Project`.
/// Fails closed: validates target snapshot relationship closure BEFORE altering repository HEAD.
/// Refuses when working tree is dirty (Â§10.8).
pub fn switch_branch(repo: &Repository, target_branch_id: &str) -> io::Result<Option<Project>> {
    let _lock = RepoLock::acquire(&repo.root, "switch_branch")?;
    TransactionManager::check_recovery_required(&repo.root)?;

    // Check dirty working state against current branch HEAD
    let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
    if working_file.exists() {
        let manifest = crate::repository::RefsManifest::load(&repo.root)?;
        let current_cid = match manifest.head.branch {
            Some(ref branch_id) => repo.get_branch(branch_id)?.head_commit_id,
            None => manifest.head.detached_commit,
        };
        if let Some(ref cid) = current_cid {
            let current_commit = repo.read_commit(cid)?;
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

    // RS-2: decode_project validated relationship closure only. The full
    // publication gate (adapter validation) must also pass BEFORE HEAD
    // moves, so an invalid branch head fails closed with refs untouched.
    if let Some(ref proj) = restored_project {
        super::validate_publication_gate(proj)?;
    }

    // 2. Only after target project is validated, perform atomic branch switch
    let target_hash = restored_project
        .as_ref()
        .map(|p| canonicalize_project(p).map(|(_, h)| h))
        .transpose()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let tx = TransactionManager::begin(
        repo,
        TransactionType::SwitchBranch,
        serde_json::json!({
            "target_branch_id": target_branch_id,
        }),
        target_hash,
    )?;

    let tx_for_work = tx.clone();
    let publish_result = (|| -> io::Result<()> {
        let before_evidence = crate::transaction::read_before_evidence(
            &repo.root,
            &tx_for_work.tx_id,
        )?
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
            )
        })?;
        if let Some(ref proj) = restored_project {
            let (canonical_bytes, snap_hash) = canonicalize_project(proj)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            if working_file.exists() {
                super::stage_target(repo, &tx_for_work.tx_id, &canonical_bytes, &snap_hash)?;
                repo.publish_head_branch(target_branch_id, &tx_for_work.tx_id, &before_evidence)?;
                super::materialize_target(repo, &tx_for_work.tx_id, &working_file, &snap_hash)?;
                TransactionManager::commit(
                    repo,
                    tx_for_work,
                    Some(target_branch_id.to_string()),
                    branch.head_commit_id,
                    None,
                )?;
                return Ok(());
            }
        }
        repo.publish_head_branch(target_branch_id, &tx_for_work.tx_id, &before_evidence)?;
        TransactionManager::commit(
            repo,
            tx_for_work,
            Some(target_branch_id.to_string()),
            branch.head_commit_id,
            None,
        )?;
        Ok(())
    })();

    if let Err(e) = publish_result {
        return Err(super::compensation_error(repo, tx, e));
    }

    Ok(restored_project)
}
