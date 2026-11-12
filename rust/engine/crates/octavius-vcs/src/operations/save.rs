//! Save version operation conforming to Â§10.1 and Â§10.8.

use crate::canonical::canonicalize_project;
use crate::diff::diff_projects;
use crate::objects::{
    CommitObject, CommitSummary, CompressionCodec, DiffSummary, SnapshotObject,
};
use crate::repository::Repository;
use crate::transaction::{RepoLock, TransactionManager, TransactionType};
use octavius_core::model::Project;
use serde::{Deserialize, Serialize};
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveVersionResult {
    pub commit_id: String,
    pub is_new: bool,
    pub summary: CommitSummary,
}

pub fn save_version(
    repo: &Repository,
    project: &Project,
    message: Option<String>,
    author: Option<String>,
    thumbnail_bytes: Option<&[u8]>,
) -> io::Result<SaveVersionResult> {
    save_version_expected_branch(repo, project, message, author, thumbnail_bytes, None)
}

/// Internal entry point for the forward-restore gap: optionally pins the
/// active branch identity captured under the caller's lock. The guard runs
/// after the lock is reacquired and BEFORE any state-dependent read, staging,
/// materialization or publication; on mismatch the operation fails closed
/// with `BranchIdentityMismatch` and changes nothing. When `expected_branch`
/// is `None` the behaviour is identical to the historical un-guarded path.
pub(crate) fn save_version_expected_branch(
    repo: &Repository,
    project: &Project,
    message: Option<String>,
    author: Option<String>,
    thumbnail_bytes: Option<&[u8]>,
    expected_branch: Option<&str>,
) -> io::Result<SaveVersionResult> {
    let _lock = RepoLock::acquire(&repo.root, "save_version")?;
    TransactionManager::check_recovery_required(&repo.root)?;

    let active_branch = repo.get_head_branch()?;
    if let Some(expected) = expected_branch {
        if active_branch.id != expected {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "BranchIdentityMismatch: forward restore captured branch '{expected}' at invocation, but branch '{}' is active now; \
                     refusing to stage, materialize, publish or commit a version on the wrong line. Retry on the intended branch.",
                    active_branch.id
                ),
            ));
        }
    }
    let active_branch_id = active_branch.id;
    let head_commit_id = active_branch.head_commit_id;

    // 0. Canonical publication validation gate (Â§B, Â§10.1, Â§10.8)
    super::validate_publication_gate(project)?;

    // 1. Canonicalize project payload and compute hash
    let (canonical_bytes, snapshot_hash) = canonicalize_project(project)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // 2. Check deduplication against HEAD
    if let Some(ref head_id) = head_commit_id {
        if let Ok(head_commit) = repo.read_commit(head_id) {
            if head_commit.snapshot_id == snapshot_hash {
                if let Ok(summary) = repo.read_summary(head_id) {
                    return Ok(SaveVersionResult {
                        commit_id: head_id.clone(),
                        is_new: false,
                        summary,
                    });
                }
            }
        }
    }

    // 2b. Capture durable compensation context BEFORE any mutation.
        // 3. Begin transaction (targeted: the transaction knows its target hash)
    let tx = TransactionManager::begin(
        repo,
        TransactionType::SaveVersion,
        serde_json::json!({
            "branch_id": active_branch_id,
            "snapshot_hash": snapshot_hash,
        }),
        Some(snapshot_hash.clone()),
    )?;

    let tx_for_work = tx.clone();
    let result = (|| -> io::Result<SaveVersionResult> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        // 4. Save snapshot object (chunked storage first; legacy fallback is the invariant)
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

        // 5. Calculate Diff against parent
        let (diff_summary, sequence_number) = if let Some(ref parent_id) = head_commit_id {
            let parent_commit = repo.read_commit(parent_id)?;
            let parent_snapshot = repo.read_snapshot(&parent_commit.snapshot_id)?;
            let parent_project = parent_snapshot.decode_project()?;
            let diff = diff_projects(&parent_project, project);
            (diff.summary, parent_commit.sequence_number + 1)
        } else {
            (DiffSummary::default(), 1)
        };

        // 6. Write Commit Object
        let parents = head_commit_id.clone().into_iter().collect::<Vec<_>>();
        let commit_obj = CommitObject::create(
            parents.clone(),
            snapshot_hash.clone(),
            sequence_number,
            now,
            message.clone(),
            author,
            1,
            repo.meta.application_version.clone(),
            active_branch_id.clone(),
        );
        let commit_id = commit_obj.id.clone();
        repo.write_commit(&commit_obj)?;

        // 7. Write thumbnail if provided
        if let Some(thumb) = thumbnail_bytes {
            let _ = repo.write_thumbnail(&commit_id, thumb);
        }

        // 8. Write Commit Summary
        let summary = CommitSummary {
            commit_id: commit_id.clone(),
            created_at: now,
            message,
            sequence_number,
            branch_id: active_branch_id.clone(),
            parent_ids: parents,
            diff_summary,
        };
        repo.write_summary(&summary)?;

        // 9. Stage + verify the target project BEFORE any refs publication (M-1)
        super::stage_target(repo, &tx.tx_id, &canonical_bytes, &snapshot_hash)?;

        // 10. Update Branch Ref and Reflog — whole-manifest, evidence-verified publication.
        let action_msg = format!("Version {sequence_number}");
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
            "save_version",
            Some(&action_msg),
            &tx.tx_id,
            &before_evidence,
        )?;

        // 11. Materialize the staged target into the working file and verify it
        let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        super::materialize_target(repo, &tx.tx_id, &working_file, &snapshot_hash)?;

        // 10. Commit transaction
        TransactionManager::commit(
            repo,
            tx_for_work,
            Some(active_branch_id),
            Some(commit_id.clone()),
            Some(snapshot_hash),
        )?;

        Ok(SaveVersionResult {
            commit_id,
            is_new: true,
            summary,
        })
    })();

    match result {
        Ok(v) => Ok(v),
        Err(e) => {
            Err(super::compensation_error(repo, tx, e))
        }
    }
}
