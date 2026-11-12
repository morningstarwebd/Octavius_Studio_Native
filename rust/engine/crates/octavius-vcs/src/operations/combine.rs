//! Combine (merge) operation and multi-parent merge commits (Â§9.6, Â§10.1).

use crate::canonical::canonicalize_project;
use crate::dag::CommitDag;
use crate::diff::diff_projects;
use crate::merge::{
    find_unique_merge_base, resolve_merge_conflicts, three_way_merge, ConflictResolutionMap,
    MergeConflict, MergeResult, MergeBaseResult,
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
pub enum CombineResult {
    Success {
        commit_id: String,
        merged_project: Project,
    },
    Conflict {
        conflicts: Vec<MergeConflict>,
        partial_project: Project,
    },
}

/// Combines (merges) another branch or commit into the active branch line.
/// If `expected_head_commit_id` is supplied and does not match active branch HEAD,
/// the operation is rejected to prevent applying resolutions against a stale base.
pub fn combine_branches(
    repo: &Repository,
    source_commit_id: &str,
    resolutions: Option<&ConflictResolutionMap>,
    expected_head_commit_id: Option<&str>,
) -> io::Result<CombineResult> {
    let _lock = RepoLock::acquire(&repo.root, "combine_branches")?;
    TransactionManager::check_recovery_required(&repo.root)?;

    let active_branch = repo.get_head_branch()?;
    let our_head_id = match active_branch.head_commit_id {
        Some(id) => id,
        None => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Active branch has no versions to combine into",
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

    if our_head_id == source_commit_id {
        let commit = repo.read_commit(&our_head_id)?;
        let proj = repo
            .read_snapshot(&commit.snapshot_id)?
            .decode_project()?;
        return Ok(CombineResult::Success {
            commit_id: our_head_id,
            merged_project: proj,
        });
    }

    // 1. Find the unique maximal common ancestor (MCA). Fail closed on
    // ambiguous bases or unrelated histories â€” an arbitrary tie-break would
    // silently merge against the wrong base (R4).
    let dag = CommitDag::load_from_repo(repo)?;
    let lca_id = match find_unique_merge_base(&dag, &our_head_id, source_commit_id) {
        MergeBaseResult::Unique(id) => id,
        MergeBaseResult::AmbiguousMergeBase { candidates } => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Ambiguous merge base between '{our_head_id}' and '{source_commit_id}'; maximal common ancestors: {candidates:?}; refusing to merge against an arbitrary base"
                ),
            ));
        }
        MergeBaseResult::UnrelatedHistories => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Unrelated histories between '{our_head_id}' and '{source_commit_id}'; refusing to combine without a common ancestor"
                ),
            ));
        }
    };

    // 2. Decode snapshots
    let base_proj = repo
        .read_snapshot(&repo.read_commit(&lca_id)?.snapshot_id)?
        .decode_project()?;
    let our_proj = repo
        .read_snapshot(&repo.read_commit(&our_head_id)?.snapshot_id)?
        .decode_project()?;
    let their_proj = repo
        .read_snapshot(&repo.read_commit(source_commit_id)?.snapshot_id)?
        .decode_project()?;

    // 3. Perform 3-way merge
    let merge_outcome = three_way_merge(&base_proj, &our_proj, &their_proj);

    match merge_outcome {
        MergeResult::Clean { merged_project } => {
            let merge_commit_id = save_merge_commit(
                repo,
                &merged_project,
                &our_head_id,
                source_commit_id,
                "Combined version lines",
            )?;
            Ok(CombineResult::Success {
                commit_id: merge_commit_id,
                merged_project,
            })
        }
        MergeResult::Conflicted {
            conflicts,
            partial_project,
        } => {
            if let Some(res_map) = resolutions {
                match resolve_merge_conflicts(&base_proj, &our_proj, &their_proj, res_map) {
                    Ok(resolved_project) => {
                        let merge_commit_id = save_merge_commit(
                            repo,
                            &resolved_project,
                            &our_head_id,
                            source_commit_id,
                            "Combined version lines with resolved conflicts",
                        )?;
                        Ok(CombineResult::Success {
                            commit_id: merge_commit_id,
                            merged_project: resolved_project,
                        })
                    }
                    Err(e) => {
                        // Fail closed with error specificity (directive: unsupported
                        // scopes must be clearly identified; refs preserved unchanged).
                        Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Resolution failed (nothing published): {e}"),
                        ))
                    }
                }
            } else {
                Ok(CombineResult::Conflict {
                    conflicts,
                    partial_project,
                })
            }
        }
    }
}

/// Internal helper to write a 2-parent merge commit.
fn save_merge_commit(
    repo: &Repository,
    project: &Project,
    parent1: &str,
    parent2: &str,
    message: &str,
) -> io::Result<String> {
    // 0. Canonical publication validation gate (Â§B, Â§10.1, Â§10.8)
    super::validate_publication_gate(project)?;

        let active_branch = repo.get_head_branch()?;
    let active_branch_id = active_branch.id;
    let (canonical_bytes, snapshot_hash) = canonicalize_project(project)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let tx = TransactionManager::begin(
        repo,
        TransactionType::CombineBranches,
        serde_json::json!({
            "parent1": parent1,
            "parent2": parent2,
            "snapshot_hash": snapshot_hash,
        }),
        Some(snapshot_hash.clone()),
    )?;

    let result = (|| -> io::Result<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        // Persist the snapshot object (chunked first; legacy single-payload fallback is the invariant)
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

        let parent_commit = repo.read_commit(parent1)?;
        let sequence_number = parent_commit.sequence_number + 1;
        let parent_proj = repo
            .read_snapshot(&parent_commit.snapshot_id)?
            .decode_project()?;
        let diff = diff_projects(&parent_proj, project);

        let parents = vec![parent1.to_string(), parent2.to_string()];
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
            "merge",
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
