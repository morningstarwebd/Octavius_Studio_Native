//! Save version operation conforming to §10.1 and §10.8.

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
    let _lock = RepoLock::acquire(&repo.root, "save_version")?;

    let active_branch = repo.get_head_branch()?;
    let active_branch_id = active_branch.id;
    let head_commit_id = active_branch.head_commit_id;

    // 0. Validate relationship closure and core adapters before saving (§B)
    crate::relationships::validate_project_relationships(project)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("Relationship closure violation: {}", e)))?;
    let registry = crate::adapter::create_core_subsystem_registry();
    for v in registry.validate_all(project).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))? {
        if v.severity == crate::adapter::ViolationSeverity::Error
            || v.severity == crate::adapter::ViolationSeverity::Fatal
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Adapter validation violation [{}] at {}: {}", v.code, v.path, v.message),
            ));
        }
    }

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

    // 3. Begin transaction
    let tx = TransactionManager::begin(
        repo,
        TransactionType::SaveVersion,
        serde_json::json!({
            "branch_id": active_branch_id,
            "snapshot_hash": snapshot_hash,
        }),
    )?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    // 4. Save snapshot object
    let snapshot_obj = SnapshotObject::new(
        &canonical_bytes,
        &snapshot_hash,
        1,
        now,
        CompressionCodec::Gzip,
    )?;
    repo.write_snapshot(&snapshot_obj)?;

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

    // 9. Update Branch Ref and Reflog
    let action_msg = format!("Version {sequence_number}");
    repo.update_branch_head(&active_branch_id, &commit_id, "save_version", Some(&action_msg))?;

    // 9b. Update working file if it exists so 3 representations agree (§10.8)
    let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
    if working_file.exists() {
        let _ = octavius_format::atomic_write(&working_file, &canonical_bytes);
    }

    // 10. Commit transaction
    TransactionManager::commit(
        repo,
        tx,
        Some(active_branch_id),
        Some(commit_id.clone()),
        Some(snapshot_hash),
    )?;

    Ok(SaveVersionResult {
        commit_id,
        is_new: true,
        summary,
    })
}
