//! History manipulation: Restore and Rollback (Â§10.1, Â§10.8).
//!
//! Phase 4 note: `cherry_pick` and `revert_commit` were re-implemented in
//! `operations::delta_apply` (typed conflicts, resolution support, ancestry
//! guards, first-parent multi-parent handling, staleness guards, dedicated
//! TransactionTypes). The blind snapshot-op versions were removed by
//! documented Phase 4 decision.

use crate::operations::save;
use crate::repository::{refs_manifest::{RefsManifest, SafetyRef}, Repository};
use crate::transaction::{RepoLock, TransactionManager, TransactionType};
use octavius_core::model::Project;
use std::fs;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

/// Restores project state from a previous version.
/// If `create_new_version` is true, automatically appends a new forward version on the
/// active branch line ("Restored from Version X") to maintain clean append-only history.
/// In-place restores publish through the unified staged publication protocol.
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
        // M-4: capture the invocation-time active branch while the lock is held.
        // The forward save re-acquires the lock; its guard re-reads the active
        // branch and refuses to publish on any other line (see save.rs).
        let expected_branch = repo.get_head_branch()?.id.clone();
        drop(_lock);
        let msg = format!(
            "Restored from Version {} ({})",
            target_commit.sequence_number,
            &commit_id[..8.min(commit_id.len())]
        );
        save::save_version_expected_branch(repo, &project, Some(msg), None, None, Some(expected_branch.as_str()))?;
        return Ok(project);
    }

    // RS-2: the in-place restore below publishes refs WITHOUT going
    // through save_version, so the publication gate must run here too.
    // An invalid historical snapshot fails closed (nothing staged or
    // published); a snapshot satisfying current rules restores as before.
    super::validate_publication_gate(&project)?;

    let (canonical_bytes, snapshot_hash) = crate::canonical::canonicalize_project(&project)
        .map(|(b, h)| (b, h))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let tx = TransactionManager::begin(
        repo,
        TransactionType::RestoreVersion,
        serde_json::json!({ "target_commit_id": commit_id }),
        Some(snapshot_hash.clone()),
    )?;

    let tx_for_work = tx.clone();
    let result = (|| -> io::Result<()> {
        // M-1: stage + verify the target BEFORE any (refs-free) publication path.
        super::stage_target(repo, &tx_for_work.tx_id, &canonical_bytes, &snapshot_hash)?;
        let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        super::materialize_target(repo, &tx_for_work.tx_id, &working_file, &snapshot_hash)?;
        // Restore postcondition: the restore must NOT report success while the
        // working file is absent or not byte-identical to the expected snapshot hash.
        if !working_file.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!(
                    "MissingWorkingFile: restored working file at '{}' does not exist; refusing to report a successful restore.",
                    working_file.display()
                ),
            ));
        }
        let on_disk = fs::read(&working_file)?;
        if crate::canonical::sha256_hex(&on_disk) != snapshot_hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Restore verification failed: working file bytes do not match the expected snapshot hash after publication."
            ));
        }
        TransactionManager::commit(repo, tx_for_work, None, Some(commit_id.to_string()), Some(snapshot_hash))?;
        Ok(())
    })();
    match result {
        Ok(()) => Ok(project),
        Err(e) => Err(super::compensation_error(repo, tx, e)),
    }
}

/// Moves a branch pointer backwards with an automatic safety reference.
///
/// Publication contract (Stage 1):
/// 1. Target commit read, verified (hash), and its snapshot decoded BEFORE any mutation.
/// 2. Working file verified against `HEAD` (backend-enforced dirty guard).
/// 3. Target must be an ancestor of the current HEAD; current-HEAD rollback is refused.
/// 4. A single `RefsManifest` publication moves branch HEAD, registers the safety pin,
///    and advances the generation together.
/// 5. Working file is replaced through staged publication and verified against the
///    target snapshot before the transaction is committed.
pub fn rollback_branch(
    repo: &Repository,
    branch_id: &str,
    target_commit_id: &str,
) -> io::Result<Project> {
    let _lock = RepoLock::acquire(&repo.root, "rollback_branch")?;
    TransactionManager::check_recovery_required(&repo.root)?;

    let branch = repo.get_branch(branch_id)?;
    let current_head = branch.head_commit_id.clone().unwrap_or_default();

    // --- Validation BEFORE any mutation (previously after refs moved) ---
    let target_commit = repo.read_commit(target_commit_id).map_err(|e| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("Rollback target '{target_commit_id}' is not a readable commit: {e}"),
        )
    })?;
    let target_snapshot = repo.read_snapshot(&target_commit.snapshot_id)?;
    let target_project = target_snapshot.decode_project()?;
    let (target_bytes, target_hash) = crate::canonical::canonicalize_project(&target_project)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // RS-2: rollback publishes refs directly — gate the target snapshot
    // before any mutation, exactly like a fresh save would.
    super::validate_publication_gate(&target_project)?;

    if current_head == target_commit_id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Rollback target '{target_commit_id}' is already the current HEAD of branch '{branch_id}'"),
        ));
    }
    let ancestors = crate::dag::all_ancestors(repo, &current_head)?;
    let in_history = current_head.is_empty() || ancestors.contains(target_commit_id);
    // Rollback authorization is deliberately SEPARATE from GC pin semantics:
    // only unexpired `rollback_pin`s scoped to THIS branch extend eligibility
    // to their ancestry (redo contract). Manual pins never authorize.
    let elig_now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let mut pinned_history = std::collections::HashSet::new();
    for (_, pin) in repo.list_safety_refs()? {
        if !super::is_64_hex(&pin.commit) {
            continue;
        }
        if !pin.authorizes_rollback(branch_id, elig_now) {
            continue;
        }
        if let Ok(pin_ancestors) = crate::dag::all_ancestors(repo, &pin.commit) {
            pinned_history.extend(pin_ancestors);
        }
    }
    if !in_history && !pinned_history.contains(target_commit_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Rollback target '{target_commit_id}' is neither an ancestor of the current HEAD '{current_head}' nor a commit pinned by a rollback safety reference; refusing non-ancestor rollback"),
        ));
    }

    // Backend-enforced dirty guard (working file vs. HEAD snapshot identity).
    let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
    if !current_head.is_empty() && working_file.exists() {
        let head_commit = repo.read_commit(&current_head)?;
        let disk_bytes = std::fs::read(&working_file)?;
        if crate::canonical::sha256_hex(&disk_bytes) != head_commit.snapshot_id {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "WorkingTreeDirty: working tree has uncommitted modifications; refusing rollback until you save or discard them",
            ));
        }
    }

        let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let safety_id = format!("rollback_{branch_id}_{now}");

    let tx = TransactionManager::begin(
        repo,
        TransactionType::RollbackBranch,
        serde_json::json!({
            "branch_id": branch_id,
            "target_commit_id": target_commit_id,
        }),
        Some(target_hash.clone()),
    )?;

    let tx_for_work = tx.clone();
    let result = (|| -> io::Result<()> {
        // --- M-1: persist + verify the staged target BEFORE any refs publication ---
        super::stage_target(repo, &tx_for_work.tx_id, &target_bytes, &target_hash)?;

        // --- Single logical reference publication:
        //      branch HEAD := target, safety pin := current_head, generation += 1.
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
        let safety_transition = crate::transaction::RefsTransition {
            transition_id: crate::transaction::refs_transition_id(),
            transition_index: 0,
            op: "safety_pin_create".to_string(),
            r#ref: serde_json::json!({ "kind": "safety_pin", "pin_id": safety_id }),
            before: serde_json::json!({ "absent": true }),
            after: serde_json::json!({
                "commit_id": current_head,
                "reason": format!("branch_rollback:{}", branch_id),
                "created_at": now,
            }),
        };
        let head_transition = crate::transaction::RefsTransition {
            transition_id: crate::transaction::refs_transition_id(),
            transition_index: 1,
            op: "branch_head".to_string(),
            r#ref: serde_json::json!({ "kind": "branch_head", "branch_id": branch_id }),
            before: serde_json::json!({ "head_commit_id": current_head }),
            after: serde_json::json!({ "head_commit_id": target_commit_id }),
        };
        let manifest = RefsManifest::load(&repo.root)?;
        crate::transaction::refs_publication::publish_refs_transitions(
            repo,
            &tx_for_work.tx_id,
            manifest,
            vec![safety_transition, head_transition],
            Some(&before_evidence),
            |m| {
                m.branches
                    .insert(branch_id.to_string(), Some(target_commit_id.to_string()));
                m.safety.insert(
                    safety_id.clone(),
                    SafetyRef::rollback_pin(current_head.clone(), branch_id, &tx_for_work.tx_id, now),
                );
            },
        )?;

        // --- Reflog coordinated with the transaction id ---
        {
            use crate::repository::reflog::{append_head_reflog, append_reflog};
            use crate::objects::ReflogEntry;
            let reflog_entry = ReflogEntry {
                timestamp: now,
                old_commit_id: Some(current_head.clone()),
                new_commit_id: Some(target_commit_id.to_string()),
                action: "rollback".to_string(),
                message: Some(format!("Rollback via transaction {}", tx_for_work.tx_id)),
            };
            append_reflog(&repo.root, branch_id, &reflog_entry)?;
            append_head_reflog(&repo.root, &reflog_entry)?;
        }

        // --- Materialize the staged target into the working project file ---
        let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        super::materialize_target(repo, &tx_for_work.tx_id, &working_file, &target_hash)?;

        TransactionManager::commit(
            repo,
            tx_for_work,
            Some(branch_id.to_string()),
            Some(target_commit_id.to_string()),
            Some(target_hash),
        )?;
        Ok(())
    })();

    match result {
        Ok(()) => Ok(target_project),
        Err(e) => Err(super::compensation_error(repo, tx, e)),
    }
}

