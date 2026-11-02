//! Octavius Version Control System (VCS) Engine.
//!
//! Provides native, production-grade content-addressed project snapshots, DAG topology,
//! branch lines, semantic timeline diffing, three-way combine (merge), milestones,
//! transaction safety, and maintenance.

pub mod canonical;
pub mod dag;
pub mod diff;
pub mod maintenance;
pub mod merge;
pub mod objects;
pub mod operations;
pub mod repository;
pub mod transaction;

pub use canonical::{canonicalize_project, sha256_hex, strip_transient_ui_state};
pub use dag::{all_ancestors, find_merge_base, generate_graph_view, GraphEdge, GraphNode, GraphView};
pub use diff::{
    diff_projects, ChangeType, ClipChangeDetail, ClipDiffItem, MarkerDiffItem, SemanticDiffReport,
    TrackDiffItem, TransitionDiffItem,
};
pub use maintenance::{GcReport, IntegrityReport, VcsMaintenance};
pub use merge::{
    resolve_merge_conflicts, three_way_merge, ConflictResolutionMap, MergeConflict,
    MergeConflictDetail, MergeResult, ResolutionChoice,
};
pub use objects::{
    compress_payload, decompress_payload, BranchRef, CommitObject, CommitSummary, CompressionCodec,
    DiffSummary, MilestoneRef, ReflogEntry, SnapshotObject, FORMAT_COMMIT, FORMAT_SNAPSHOT,
};
pub use operations::{CombineResult, SaveVersionResult, VcsOperations};
pub use repository::{
    Repository, DEFAULT_BRANCH_COLOR, DEFAULT_BRANCH_NAME, HEAD_FILE, REPO_META_FILE, VCS_DIR,
};
pub use transaction::{TransactionManager, TransactionRecord, TransactionStatus, TransactionType};

use octavius_core::model::Project;
use std::io;
use std::path::Path;

/// Unified high-level VCS Engine facade for desktop application and Tauri bridge.
#[derive(Debug, Clone)]
pub struct VcsEngine {
    pub repo: Repository,
}

impl VcsEngine {
    /// Opens or initializes a VCS repository for the given project directory and ID.
    pub fn open_or_init(project_dir: &Path, project_id: &str) -> io::Result<Self> {
        let repo = Repository::open_or_init(project_dir, project_id)?;
        // Recover any interrupted transactions from previous session
        let _ = TransactionManager::recover_interrupted_transactions(&repo);
        Ok(Self { repo })
    }

    /// Saves the current project state as a permanent version on the active branch line.
    pub fn save_version(
        &self,
        project: &Project,
        message: Option<String>,
        author: Option<String>,
        thumbnail_bytes: Option<&[u8]>,
    ) -> io::Result<SaveVersionResult> {
        VcsOperations::save_version(&self.repo, project, message, author, thumbnail_bytes)
    }

    /// Retrieves complete DAG graph view for UI rendering.
    pub fn get_graph_view(&self) -> io::Result<GraphView> {
        generate_graph_view(&self.repo)
    }

    /// Lists all commits on the active branch line in topological chronological order.
    pub fn list_versions(&self) -> io::Result<Vec<CommitSummary>> {
        let active_branch = self.repo.get_head_branch()?;
        let head_id = active_branch.head_commit_id;
        let mut summaries = Vec::new();

        if let Some(mut curr_id) = head_id {
            while let Ok(commit) = self.repo.read_commit(&curr_id) {
                if let Ok(summary) = self.repo.read_summary(&curr_id) {
                    summaries.push(summary);
                }
                if let Some(first_parent) = commit.parents.first() {
                    curr_id = first_parent.clone();
                } else {
                    break;
                }
            }
        }

        Ok(summaries)
    }

    /// Compares two versions or current project against a version.
    pub fn compare_versions(
        &self,
        base_commit_id: &str,
        target_commit_id: &str,
    ) -> io::Result<SemanticDiffReport> {
        let base_commit = self.repo.read_commit(base_commit_id)?;
        let target_commit = self.repo.read_commit(target_commit_id)?;

        let base_proj = self
            .repo
            .read_snapshot(&base_commit.snapshot_id)?
            .decode_project()?;

        let target_proj = self
            .repo
            .read_snapshot(&target_commit.snapshot_id)?
            .decode_project()?;

        Ok(diff_projects(&base_proj, &target_proj))
    }

    /// Switches the active branch line, returning the restored project state for hydration.
    pub fn switch_branch(&self, target_branch_id: &str) -> io::Result<Option<Project>> {
        VcsOperations::switch_branch(&self.repo, target_branch_id)
    }

    /// Creates a new branch line.
    pub fn create_branch(
        &self,
        name: &str,
        from_commit_id: Option<String>,
        color: Option<String>,
    ) -> io::Result<BranchRef> {
        VcsOperations::create_branch(&self.repo, name, from_commit_id, color)
    }

    /// Restores project state from a previous version.
    pub fn restore_version(
        &self,
        commit_id: &str,
        create_new_version: bool,
    ) -> io::Result<Project> {
        VcsOperations::restore_version(&self.repo, commit_id, create_new_version)
    }

    /// Previews project state from a previous version without modifying active branch HEAD.
    pub fn preview_version(&self, commit_id: &str) -> io::Result<Project> {
        let commit = self.repo.read_commit(commit_id)?;
        let snapshot = self.repo.read_snapshot(&commit.snapshot_id)?;
        snapshot.decode_project()
    }

    /// Combines (merges) another branch or commit into the active branch line.
    /// If `expected_head_commit_id` is supplied, rejects stale combinations if HEAD moved.
    pub fn combine_branches(
        &self,
        source_commit_id: &str,
        resolutions: Option<&ConflictResolutionMap>,
        expected_head_commit_id: Option<&str>,
    ) -> io::Result<CombineResult> {
        VcsOperations::combine_branches(
            &self.repo,
            source_commit_id,
            resolutions,
            expected_head_commit_id,
        )
    }

    /// Creates an independent milestone tag on a version.
    pub fn create_milestone(
        &self,
        commit_id: &str,
        name: &str,
        description: Option<String>,
        color: Option<String>,
        is_protected: bool,
    ) -> io::Result<MilestoneRef> {
        let _ = color; // Stored in milestone metadata if needed
        self.repo
            .create_milestone(commit_id, name, is_protected, description.as_deref())
    }

    /// Deletes a milestone tag.
    pub fn delete_milestone(&self, milestone_id: &str) -> io::Result<()> {
        self.repo.delete_milestone(milestone_id)
    }

    /// Rolls back branch pointer backwards with an automatic safety reference.
    pub fn rollback_branch(
        &self,
        branch_id: &str,
        target_commit_id: &str,
    ) -> io::Result<Project> {
        VcsOperations::rollback_branch(&self.repo, branch_id, target_commit_id)
    }

    /// Inverts the changes introduced by a specific historical version and creates a forward commit.
    pub fn revert_commit(&self, commit_id: &str) -> io::Result<SaveVersionResult> {
        VcsOperations::revert_commit(&self.repo, commit_id)
    }

    /// Verifies repository integrity.
    pub fn verify_integrity(&self) -> io::Result<IntegrityReport> {
        VcsMaintenance::verify_integrity(&self.repo)
    }
}
