//! High-level VCS operations: Save, Branch, Switch, Restore, Combine, Revert, Rollback, Milestones.
//!
//! Modular architecture conforming to §10.1, §10.8, and §20.2 physical line limit.

pub mod branch;
pub mod combine;
pub mod delta_apply;
pub mod history;
pub mod render_manifest;
pub mod save;

pub use branch::{create_branch, switch_branch};
pub use combine::{combine_branches, CombineResult};
pub use delta_apply::{cherry_pick_commit, revert_commit, DeltaResult};
pub use history::{restore_version, rollback_branch};
pub use render_manifest::{
    build_render_manifest, manifest_to_json, verify_render_manifest, ManifestVerificationReport,
    RenderManifest, RenderManifestEntry, EXPORT_SNAPSHOT_ABI, MANIFEST_SCHEMA_VERSION,
    MASK_SEGMENTATION_MODEL,
};
pub use save::{save_version, SaveVersionResult};

use crate::merge::ConflictResolutionMap;
use crate::objects::BranchRef;
use crate::repository::Repository;
use octavius_core::model::Project;
use std::io;

pub struct VcsOperations;

impl VcsOperations {
    #[inline]
    pub fn save_version(
        repo: &Repository,
        project: &Project,
        message: Option<String>,
        author: Option<String>,
        thumbnail_bytes: Option<&[u8]>,
    ) -> io::Result<SaveVersionResult> {
        save::save_version(repo, project, message, author, thumbnail_bytes)
    }

    #[inline]
    pub fn create_branch(
        repo: &Repository,
        name: &str,
        from_commit_id: Option<String>,
        color: Option<String>,
    ) -> io::Result<BranchRef> {
        branch::create_branch(repo, name, from_commit_id, color)
    }

    #[inline]
    pub fn switch_branch(repo: &Repository, target_branch_id: &str) -> io::Result<Option<Project>> {
        branch::switch_branch(repo, target_branch_id)
    }

    #[inline]
    pub fn restore_version(
        repo: &Repository,
        commit_id: &str,
        create_new_version: bool,
    ) -> io::Result<Project> {
        history::restore_version(repo, commit_id, create_new_version)
    }

    #[inline]
    pub fn rollback_branch(
        repo: &Repository,
        branch_id: &str,
        target_commit_id: &str,
    ) -> io::Result<Project> {
        history::rollback_branch(repo, branch_id, target_commit_id)
    }

    #[inline]
    pub fn combine_branches(
        repo: &Repository,
        source_commit_id: &str,
        resolutions: Option<&ConflictResolutionMap>,
        expected_head_commit_id: Option<&str>,
    ) -> io::Result<CombineResult> {
        combine::combine_branches(repo, source_commit_id, resolutions, expected_head_commit_id)
    }

    #[inline]
    pub fn cherry_pick(
        repo: &Repository,
        source_commit_id: &str,
        resolutions: Option<&ConflictResolutionMap>,
        expected_head_commit_id: Option<&str>,
    ) -> io::Result<DeltaResult> {
        delta_apply::cherry_pick_commit(repo, source_commit_id, resolutions, expected_head_commit_id)
    }

    #[inline]
    pub fn revert_commit(
        repo: &Repository,
        commit_id: &str,
        resolutions: Option<&ConflictResolutionMap>,
        expected_head_commit_id: Option<&str>,
    ) -> io::Result<DeltaResult> {
        delta_apply::revert_commit(repo, commit_id, resolutions, expected_head_commit_id)
    }

    #[inline]
    pub fn validate_publication_gate(project: &Project) -> io::Result<()> {
        validate_publication_gate(project)
    }
}

/// Canonical pre-publication validation gate conforming to §B, §10.1, and §10.8.
///
/// Must be executed before beginning a transaction or writing any snapshot/commit
/// for both normal version saves (`save_version`) and branch merges (`save_merge_commit`).
///
/// 1. Validates whole-project relational closure (`validate_project_relationships`).
/// 2. Validates all registered subsystem adapters (`create_core_subsystem_registry().validate_all`).
/// 3. Severity policy: `Error` and `Fatal` block publication; `Warning` and `Info` are permitted.
pub fn validate_publication_gate(project: &Project) -> io::Result<()> {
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
    Ok(())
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

        let res1 = VcsOperations::save_version(&repo, &p1, Some("Initial v1".into()), None, None).unwrap();
        assert!(res1.is_new);
        assert_eq!(res1.summary.sequence_number, 1);

        let res1_dup = VcsOperations::save_version(&repo, &p1, Some("Duplicate".into()), None, None).unwrap();
        assert!(!res1_dup.is_new);
        assert_eq!(res1_dup.commit_id, res1.commit_id);

        let mut p2 = p1.clone();
        p2.clips.get_mut("clip-video-interview-1").unwrap().display.from += 100.0;
        let res2 = VcsOperations::save_version(&repo, &p2, Some("Version 2".into()), None, None).unwrap();
        assert!(res2.is_new);
        assert_eq!(res2.summary.sequence_number, 2);

        let branch = VcsOperations::create_branch(&repo, "Experimental", Some(res1.commit_id), None).unwrap();
        assert_eq!(branch.name, "Experimental");

        let switched_p = VcsOperations::switch_branch(&repo, &branch.id).unwrap().unwrap();
        assert_eq!(switched_p.id, p1.id);
    }
}
