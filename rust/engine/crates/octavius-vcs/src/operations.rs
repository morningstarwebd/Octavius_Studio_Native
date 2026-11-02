//! High-level VCS operations: Save, Branch, Switch, Restore, Combine, Revert, Rollback, Milestones.
//!
//! Orchestrates repositories, content-addressed objects, transactions, diffs, and DAG updates.

use crate::canonical::canonicalize_project;
use crate::dag::find_merge_base;
use crate::diff::diff_projects;
use crate::merge::{
    resolve_merge_conflicts, three_way_merge, ConflictResolutionMap, MergeConflict, MergeResult,
};
use crate::objects::{
    BranchRef, CommitObject, CommitSummary, CompressionCodec, DiffSummary, SnapshotObject,
};
use crate::repository::Repository;
use crate::transaction::{TransactionManager, TransactionType};
use octavius_core::model::Project;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveVersionResult {
    pub commit_id: String,
    pub is_new: bool,
    pub summary: CommitSummary,
}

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

pub struct VcsOperations;

impl VcsOperations {
    /// Saves the current project state as a permanent version on the active branch line.
    ///
    /// Deduplicates automatically: if the canonical payload matches the current branch HEAD,
    /// returns the existing commit with `is_new: false`.
    pub fn save_version(
        repo: &Repository,
        project: &Project,
        message: Option<String>,
        author: Option<String>,
        thumbnail_bytes: Option<&[u8]>,
    ) -> io::Result<SaveVersionResult> {
        let active_branch = repo.get_head_branch()?;
        let active_branch_id = active_branch.id;
        let head_commit_id = active_branch.head_commit_id;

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

    /// Creates a new branch line starting from `from_commit_id` (or active HEAD).
    pub fn create_branch(
        repo: &Repository,
        name: &str,
        from_commit_id: Option<String>,
        color: Option<String>,
    ) -> io::Result<BranchRef> {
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
    pub fn switch_branch(repo: &Repository, target_branch_id: &str) -> io::Result<Option<Project>> {
        let branch = repo.get_branch(target_branch_id)?;

        let tx = TransactionManager::begin(
            repo,
            TransactionType::SwitchBranch,
            serde_json::json!({
                "target_branch_id": target_branch_id,
            }),
        )?;

        repo.set_head_branch(target_branch_id)?;

        let restored_project = if let Some(ref commit_id) = branch.head_commit_id {
            let commit = repo.read_commit(commit_id)?;
            let snapshot = repo.read_snapshot(&commit.snapshot_id)?;
            let proj = snapshot.decode_project()?;
            Some(proj)
        } else {
            None
        };

        TransactionManager::commit(
            repo,
            tx,
            Some(target_branch_id.to_string()),
            branch.head_commit_id,
            None,
        )?;

        Ok(restored_project)
    }

    /// Restores project state from a previous version.
    ///
    /// If `create_new_version` is true, automatically appends a new forward version on the
    /// active branch line ("Restored from Version X") to maintain clean append-only history.
    pub fn restore_version(
        repo: &Repository,
        commit_id: &str,
        create_new_version: bool,
    ) -> io::Result<Project> {
        let target_commit = repo.read_commit(commit_id)?;
        let snapshot = repo.read_snapshot(&target_commit.snapshot_id)?;
        let project = snapshot.decode_project()?;

        if create_new_version {
            let msg = format!(
                "Restored from Version {} ({})",
                target_commit.sequence_number,
                &commit_id[..8.min(commit_id.len())]
            );
            let _ = Self::save_version(repo, &project, Some(msg), None, None)?;
        }

        Ok(project)
    }

    /// Moves a branch pointer backwards with an automatic safety reference.
    pub fn rollback_branch(
        repo: &Repository,
        branch_id: &str,
        target_commit_id: &str,
    ) -> io::Result<Project> {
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

        TransactionManager::commit(
            repo,
            tx,
            Some(branch_id.to_string()),
            Some(target_commit_id.to_string()),
            None,
        )?;

        Ok(project)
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

        // 1. Find Lowest Common Ancestor (LCA)
        let lca_id = find_merge_base(repo, &our_head_id, source_commit_id)?
            .unwrap_or_else(|| our_head_id.clone());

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
                // Save 2-parent merge commit
                let merge_commit_id = Self::save_merge_commit(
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
                    let resolved_project =
                        resolve_merge_conflicts(&base_proj, &our_proj, &their_proj, res_map);
                    let merge_commit_id = Self::save_merge_commit(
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
        let active_branch = repo.get_head_branch()?;
        let active_branch_id = active_branch.id;
        let (canonical_bytes, snapshot_hash) = canonicalize_project(project)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let snapshot_obj = SnapshotObject::new(
            &canonical_bytes,
            &snapshot_hash,
            1,
            now,
            CompressionCodec::Gzip,
        )?;
        repo.write_snapshot(&snapshot_obj)?;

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
        repo.update_branch_head(&active_branch_id, &commit_id, "merge", Some(message))?;

        Ok(commit_id)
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
                Self::save_version(repo, &merged_project, Some(msg), None, None)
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
                Self::save_version(repo, &merged_project, Some(msg), None, None)
            }
            MergeResult::Conflicted { .. } => Err(io::Error::other(
                "Revert has conflicts with subsequent edits",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;
    use tempfile::tempdir;

    #[test]
    fn full_lifecycle_save_branch_and_combine() {
        let dir = tempdir().unwrap();
        let repo = Repository::open_or_init(dir.path(), "test_proj").unwrap();
        let p1 = create_test_project("op_test");

        // 1. Save Initial Version
        let res1 = VcsOperations::save_version(&repo, &p1, Some("Initial v1".into()), None, None)
            .unwrap();
        assert!(res1.is_new);
        assert_eq!(res1.summary.sequence_number, 1);

        // 2. Duplicate Save is a no-op
        let res1_dup =
            VcsOperations::save_version(&repo, &p1, Some("Duplicate".into()), None, None).unwrap();
        assert!(!res1_dup.is_new);
        assert_eq!(res1_dup.commit_id, res1.commit_id);

        // 3. Edit & Save v2
        let mut p2 = p1.clone();
        p2.clips.get_mut("clip-video-interview-1").unwrap().display.from += 100.0;
        let res2 =
            VcsOperations::save_version(&repo, &p2, Some("Version 2".into()), None, None).unwrap();
        assert!(res2.is_new);
        assert_eq!(res2.summary.sequence_number, 2);

        // 4. Create branch "Experimental"
        let branch =
            VcsOperations::create_branch(&repo, "Experimental", Some(res1.commit_id), None)
                .unwrap();
        assert_eq!(branch.name, "Experimental");

        // 5. Switch to branch
        let switched_p = VcsOperations::switch_branch(&repo, &branch.id)
            .unwrap()
            .unwrap();
        assert_eq!(switched_p.id, p1.id);
    }
}
