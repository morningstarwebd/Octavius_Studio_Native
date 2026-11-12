//! Delta-application operations (Phase 4): revert and cherry-pick.
//!
//! Both operations express their change as a three-way merge against the
//! snapshots at the boundary of the source commit, reusing the production
//! merge engine and its typed conflict machinery. Neither rewrites history;
//! each publishes exactly one single-parent commit on the active branch line.
//!
//! - `revert_commit(c)`: apply the INVERSE of commit `c`'s delta onto the
//!   current branch. `base = c`, `theirs = parent(c)`. Divergence with later
//!   edits to the same paths yields typed conflicts â€” the commit is not
//!   silently applied over them, and nothing is published until the conflict
//!   is resolved or refused.
//! - `cherry_pick_commit(c)`: apply commit `c`'s delta onto the current
//!   branch. `base = parent(c)`, `theirs = c`. If `c` is already incorporated
//!   in HEAD's ancestry, the operation refuses explicitly (no silent
//!   double-apply).
//!
//! Conventions and non-goals:
//! - A commit with no parents (root) is refused for both operations. Root
//!   reverts/picks are representable only against an empty project, which the
//!   engine cannot yet distinguish from a real first version; refusing
//!   beats inventing an empty-tree merge.
//! - Multi-parent (merge) commits revert/pick against their FIRST PARENT â€”
//!   `git revert -m 1` semantics, applied uniformly and documented here.
//! - Both operations take the same optional `expected_head_commit_id` guard as
//!   `combine_branches` â€” a stale HEAD rejects the operation rather than
//!   resolving against an unexpected base.

use crate::canonical::canonicalize_project;
use crate::dag::all_ancestors;
use crate::diff::diff_projects;
use crate::merge::{
    resolve_merge_conflicts, three_way_merge, ConflictResolutionMap, MergeConflict, MergeResult,
};
use crate::objects::{
    CommitObject, CommitSummary, CompressionCodec, SnapshotObject,
};
use crate::repository::Repository;
use crate::transaction::{RepoLock, TransactionManager, TransactionType};
use octavius_core::model::Project;
use serde::{Deserialize, Serialize};
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum DeltaResult {
    Reverted { commit_id: String, revert_of: String, project: Project },
    CherryPicked { commit_id: String, source_commit_id: String, project: Project },
    Conflict { conflicts: Vec<MergeConflict>, partial_project: Project },
}

fn short(id: &str) -> &str { &id[..id.len().min(12)] }

/// Shared engine: apply a delta (forward or inverse) of `source_commit_id`
/// as a single-parent commit on the active branch line.
fn apply_delta(
    repo: &Repository,
    source_commit_id: &str,
    inverse: bool,
    transaction_type: TransactionType,
    resolutions: Option<&ConflictResolutionMap>,
    expected_head_commit_id: Option<&str>,
    message: String,
    ref_action: &str,
) -> io::Result<DeltaResult> {
    let _lock = RepoLock::acquire(&repo.root, ref_action)?;
    TransactionManager::check_recovery_required(&repo.root)?;

    let active_branch = repo.get_head_branch()?;
    let our_head_id = match active_branch.head_commit_id {
        Some(id) => id,
        None => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Active branch has no versions to apply a change onto",
            ));
        }
    };

    if let Some(expected) = expected_head_commit_id {
        if our_head_id != expected {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!(
                    "Stale operation: Active branch HEAD has moved from '{expected}' to '{our_head_id}' during review"
                ),
            ));
        }
    }

    let source = repo.read_commit(source_commit_id)?;
    let parent_id = match source.parents.first() {
        Some(p) => p.clone(),
        None => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Commit {} has no parent (root commit); cannot revert/cherry-pick without a base snapshot",
                    short(source_commit_id)
                ),
            ));
        }
    };

    // Reachability guards, asymmetric between the two operations:
    // - revert operates on a commit already ON this branch line.
    // - cherry-pick operates on a commit NOT already incorporated here.
    let ancestry = all_ancestors(repo, &our_head_id)?;
    let already_on_branch = ancestry.contains(source_commit_id) || our_head_id == source_commit_id;
    if inverse {
        if !already_on_branch {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Commit {} is not reachable from the active branch; refusing to revert an unrelated delta",
                    short(source_commit_id)
                ),
            ));
        }
    } else if already_on_branch {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Commit {} is already incorporated into this branch; refusing a duplicate application",
                short(source_commit_id)
            ),
        ));
    }

    let source_proj = repo.read_snapshot(&source.snapshot_id)?.decode_project()?;
    let parent_proj = repo.read_snapshot(&repo.read_commit(&parent_id)?.snapshot_id)?.decode_project()?;
    let our_proj = repo.read_snapshot(&repo.read_commit(&our_head_id)?.snapshot_id)?.decode_project()?;

    // Revert: base = source snapshot (post-delta), theirs = parent snapshot (pre-delta).
    // Cherry-pick: base = parent snapshot (pre-delta), theirs = source snapshot (post-delta).
    let (base_proj, theirs_proj) = if inverse {
        (source_proj.clone(), parent_proj.clone())
    } else {
        (parent_proj.clone(), source_proj.clone())
    };

    let merge_outcome = three_way_merge(&base_proj, &our_proj, &theirs_proj);
    let merged_project = match merge_outcome {
        MergeResult::Clean { merged_project } => merged_project,
        MergeResult::Conflicted { conflicts, partial_project } => {
            if let Some(res_map) = resolutions {
                match resolve_merge_conflicts(&base_proj, &our_proj, &theirs_proj, res_map) {
                    Ok(resolved) => resolved,
                    Err(e) => {
                        // Fail closed with error specificity (directive: unsupported
                        // scopes must be clearly identified; refs preserved unchanged).
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Resolution failed (nothing published): {e}"),
                        ));
                    }
                }
            }
            else {
                return Ok(DeltaResult::Conflict { conflicts, partial_project });
            }
        }
    };

    let commit_id = save_delta_commit(
        repo,
        &merged_project,
        &our_head_id,
        &our_proj,
        transaction_type,
        &message,
        ref_action,
    )?;

    Ok(if inverse {
        DeltaResult::Reverted { commit_id, revert_of: source_commit_id.to_string(), project: merged_project }
    } else {
        DeltaResult::CherryPicked { commit_id, source_commit_id: source_commit_id.to_string(), project: merged_project }
    })
}

/// Reverts commit `commit_id` on the active branch line.
pub fn revert_commit(
    repo: &Repository,
    commit_id: &str,
    resolutions: Option<&ConflictResolutionMap>,
    expected_head_commit_id: Option<&str>,
) -> io::Result<DeltaResult> {
    let orig = repo.read_commit(commit_id).ok();
    let label = orig
        .as_ref()
        .and_then(|c| c.message.clone())
        .map(|m| m.lines().next().unwrap_or_default().to_string())
        .unwrap_or_else(|| format!("commit {}", short(commit_id)));
    let message = format!("Revert \"{label}\"");
    apply_delta(
        repo, commit_id, true, TransactionType::RevertCommit,
        resolutions, expected_head_commit_id, message, "revert",
    )
}

/// Applies commit `commit_id` onto the active branch line (cherry-pick).
pub fn cherry_pick_commit(
    repo: &Repository,
    commit_id: &str,
    resolutions: Option<&ConflictResolutionMap>,
    expected_head_commit_id: Option<&str>,
) -> io::Result<DeltaResult> {
    let orig = repo.read_commit(commit_id).ok();
    let label = orig
        .as_ref()
        .and_then(|c| c.message.clone())
        .map(|m| m.lines().next().unwrap_or_default().to_string())
        .unwrap_or_else(|| format!("commit {}", short(commit_id)));
    let message = format!("Cherry-pick \"{label}\"");
    apply_delta(
        repo, commit_id, false, TransactionType::CherryPick,
        resolutions, expected_head_commit_id, message, "cherry_pick",
    )
}

/// Internal helper to write a single-parent delta commit (revert / cherry-pick).
fn save_delta_commit(
    repo: &Repository,
    project: &Project,
    parent_id: &str,
    parent_proj: &Project,
    transaction_type: TransactionType,
    message: &str,
    ref_action: &str,
) -> io::Result<String> {
    super::validate_publication_gate(project)?;

        let active_branch = repo.get_head_branch()?;
    let active_branch_id = active_branch.id;
    let (canonical_bytes, snapshot_hash) = canonicalize_project(project)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let tx = TransactionManager::begin(
        repo,
        transaction_type,
        serde_json::json!({
            "parent": parent_id,
            "snapshot_hash": snapshot_hash,
        }),
        Some(snapshot_hash.clone()),
    )?;

    let result = (|| -> io::Result<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        // Chunked first; legacy single-payload fallback is the invariant (Phase 5.1)
        if let Err(e) = crate::objects_chunked::write_chunked_snapshot(
            &repo.root,
            &canonical_bytes,
            &snapshot_hash,
            now,
            &repo.meta.application_version,
        ) {
            eprintln!("chunked snapshot write failed: {e}; falling back to legacy single-payload storage");
            let snapshot_obj = SnapshotObject::new(
                &canonical_bytes,
                &snapshot_hash,
                1,
                now,
                CompressionCodec::Gzip,
            )?;
            repo.write_snapshot(&snapshot_obj)?;
        }

        let parent_commit = repo.read_commit(parent_id)?;
        let sequence_number = parent_commit.sequence_number + 1;
        let diff = diff_projects(parent_proj, project);

        let parents = vec![parent_id.to_string()];
        let commit_obj = CommitObject::create(
            parents.clone(),
            snapshot_hash.clone(),
            sequence_number,
            now,
            Some(message.to_string()),
            None,
            1,
            repo.meta.application_version.clone(),
            active_branch_id.clone(),
        );
        let commit_id = commit_obj.id.clone();
        repo.write_commit(&commit_obj)?;

        let summary = CommitSummary {
            commit_id: commit_id.clone(),
            created_at: now,
            message: Some(message.to_string()),
            sequence_number,
            branch_id: active_branch_id.clone(),
            parent_ids: parents,
            diff_summary: diff.summary,
        };
        repo.write_summary(&summary)?;
        super::stage_target(repo, &tx.tx_id, &canonical_bytes, &snapshot_hash)?;

        let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        let before_evidence = crate::transaction::read_before_evidence(
            &repo.root,
            &tx.tx_id,
        )?
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
            )
        })?;
        repo.publish_branch_head(
            &active_branch_id,
            &commit_id,
            ref_action,
            Some(message),
            &tx.tx_id,
            &before_evidence,
        )?;

        super::materialize_target(repo, &tx.tx_id, &working_file, &snapshot_hash)?;

        TransactionManager::commit(
            repo,
            tx.clone(),
            Some(active_branch_id),
            Some(commit_id.clone()),
            Some(snapshot_hash),
        )?;

        Ok(commit_id)
    })();

    match result {
        Ok(commit_id) => Ok(commit_id),
        Err(e) => {
            Err(super::compensation_error(repo, tx, e))
        }
    }
}
