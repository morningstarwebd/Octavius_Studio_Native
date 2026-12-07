//! High-level VCS operations: Save, Branch, Switch, Restore, Combine, Revert, Rollback, Milestones.
//!
//! Modular architecture conforming to §10.1, §10.8, and §20.2 physical line limit.

pub mod branch;
pub mod combine;
pub mod delta_apply;
mod finite_gate;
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

use crate::canonical::sha256_hex;
use crate::merge::ConflictResolutionMap;
use crate::objects::BranchRef;
use crate::repository::Repository;

/// Reference mutation inputs must be exact 64-char lowercase hex commit ids.
pub(crate) fn is_64_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
use crate::transaction::{
    PublicationStage, TransactionManager, TransactionRecord,
};
use octavius_core::model::Project;
use std::fs;
use std::io;

/// Applies the compensation protocol and returns the caller-visible error.
///
/// If compensation itself fails, the operation error carries both failures and the
/// transaction is marked `RecoveryRequired` (appended by this function), which
/// blocks subsequent mutations until explicitly reconciled. Compensation outcomes
/// are NEVER silently discarded.
///
/// A post-publication breadcrumb loss (the manifest was DURABLY published but
/// the `RefsPublished`/`RefsTransitionApplied` journal event could not be
/// appended) is NOT compensated: that would roll back a complete, durable
/// publication. The transaction is transitioned to `RecoveryRequired` and the
/// error is returned without attempting compensation.
pub(crate) fn compensation_error(
    repo: &Repository,
    record: TransactionRecord,
    error: io::Error,
) -> io::Error {
    let txn_id = record.tx_id.clone();
    let working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));

    // Once a publication has durably landed, failure of any later journal event
    // (projection rewrite, RefsPublished breadcrumb, `Committed` event) must
    // NEVER reach compensation — compensation would roll back a committed state.
    // Each marked class journals RecoveryRequired and returns without compensating.
    let runbook_note = "Recovery must reconcile from the durable publication evidence; do not roll back.";

    // Post-publication projection-sync failure: refs.json was durably published.
    if crate::transaction::is_projection_sync_lost(&error) {
        let msg = format!(
            "{error}. The repository is blocked until reconciled; refs remain durably published. \
             Projections are rebuilt from refs.json on open or manual reconciliation."
        );
        return match TransactionManager::append_recovery_required(repo, &txn_id, &msg) {
            Ok(()) => io::Error::new(io::ErrorKind::Other, msg),
            Err(append_err) => io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "{msg}; additionally, the RecoveryRequired journal event could not be appended: {append_err}. \
                     The repository is blocked; open the journal and reconcile manually before any mutation or GC."
                ),
            ),
        };
    }

    // Post-publication brokering loss: RefsPublished/`RefsTransitionApplied` journaled a failure.
    if crate::transaction::is_breadcrumb_lost(&error) {
        let msg = format!("{error}. The repository is blocked until reconciled; refs remain durably published. {runbook_note}");
        return match TransactionManager::append_recovery_required(repo, &txn_id, &msg) {
            Ok(()) => io::Error::new(io::ErrorKind::Other, msg),
            Err(append_err) => io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "{msg}; additionally, the RecoveryRequired journal event could not be appended: {append_err}. \
                     The repository is blocked; open the journal and reconcile manually before any mutation or GC."
                ),
            ),
        };
    }

    // Post-publication `Committed`-append failure: the publication is durable and
    // verified. Never compensate — journal `RecoveryRequired` and block.
    if crate::transaction::is_commit_lost(&error) {
        let msg = format!("{error}. The repository is blocked until reconciled; refs remain durably published. {runbook_note}");
        return match TransactionManager::append_recovery_required(repo, &txn_id, &msg) {
            Ok(()) => io::Error::new(io::ErrorKind::Other, msg),
            Err(append_err) => io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "{msg}; additionally, the RecoveryRequired journal event could not be appended: {append_err}. \
                     The repository is blocked; open the journal and reconcile manually before any mutation or GC."
                ),
            ),
        };
    }

    let view = match TransactionManager::load_view(&repo.root, &txn_id) {
        Ok(v) => v,
        Err(e) => {
            let msg = format!(
                "{error}; compensation could not load transaction view: {e}. The repository is blocked until reconciled."
            );
            return match TransactionManager::append_recovery_required(repo, &txn_id, &msg) {
                Ok(()) => io::Error::new(io::ErrorKind::Other, msg),
                Err(append_err) => io::Error::new(
                    io::ErrorKind::Other,
                    format!(
                        "{msg}; the RecoveryRequired journal event could not be appended: {append_err}. \
                         The repository is blocked; inspect the journal before retrying."
                    ),
                ),
            };
        }
    };

    match crate::transaction::RecoveryEngine::recover_via_compensation(
        &repo.root,
        &working_file,
        &view,
        &[view.clone()],
    ) {
        Ok(_) => error,
        Err(comp_err) => {
            let msg = format!(
                "{error}; compensation failed: {comp_err}. Transaction marked RecoveryRequired; \
                 repository is blocked until reconciled."
            );
            match TransactionManager::append_recovery_required(repo, &txn_id, &msg) {
                Ok(()) => io::Error::new(io::ErrorKind::Other, msg),
                Err(append_err) => io::Error::new(
                    io::ErrorKind::Other,
                    format!(
                        "{msg}; the RecoveryRequired journal event could not be appended: {append_err}. \
                         The repository is blocked; inspect the journal before retrying."
                    ),
                ),
            }
        }
    }
}

/// Best-effort publication-stage breadcrumb — with a mandatory journal-integrity
/// re-check.
///
/// Publication-stage breadcrumbs are BEST-EFFORT *only while the journal remains
/// readable and structurally valid*. A breadcrumb is a diagnostic aid for operators,
/// never a condition of correctness; but the journal is NOT expendable. Two failure
/// classes are deliberately distinguished:
///
/// 1. Append failure, journal re-read/fold still VALID (e.g. read-only file, lock
///    contention): the breadcrumb is dropped, a diagnostic containing the original
///    append error is recorded to stderr, and the operation proceeds under the
///    established best-effort policy. Durable state (refs + staging + verified
///    hashes) is authoritative; recovery classifies from durable state alone and
///    never depends on stage breadcrumbs.
///
/// 2. Append failure, journal re-read/fold INVALID (e.g. a short `write_all` left a
///    truncated trailing line): the operation MUST NOT report success. An explicit
///    blocking integrity error is returned, preserving BOTH the original append
///    error and the journal re-read error. Compensation is deliberately NOT
///    attempted — it depends on journal reads/writes and cannot reconcile an
///    unreadable journal. The transaction is not closed as committed; subsequent
///    mutation and GC remain fail-closed-blocked (H-2 scan) and repository open
///    refuses to expose the repository (R1) until manual reconciliation. The
///    caller must stop the operation immediately.
///
/// The re-read uses the exact parser and validation path recovery relies on
/// (`read_journal` + `TransactionView::fold`, via `load_view`). A generic file
/// existence or metadata check is NOT a substitute.
///
/// Pre-publication breadcrumbs (`WorkingFileStaged`) remain hard errors via
/// `stage_target` and never go through this function.
#[doc(hidden)]
pub fn note_stage_best_effort(
    repo: &Repository,
    txn_id: &str,
    stage: crate::transaction::PublicationStage,
) -> io::Result<()> {
    if let Err(append_err) = TransactionManager::note_stage(repo, txn_id, stage) {
        // Append failed. This failure may mean the journal merely rejected the
        // write (intact) or that it permanently corrupted the journal. The two
        // cases are indistinguishable at the call site without re-parsing the
        // journal — so re-parse it with the exact parser/fold recovery uses.
        match TransactionManager::load_view(&repo.root, txn_id) {
            Ok(_view) => {
                eprintln!(
                    "octavius-vcs: best-effort {stage:?} breadcrumb for transaction '{txn_id}' could not be recorded; \
                     journal remains readable and valid; continuing under the best-effort policy. append error: {append_err}"
                );
                return Ok(());
            }
            Err(re_read_err) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Transaction '{txn_id}' journal integrity failure on best-effort {stage:?} publication breadcrumb: \
                         publication breadcrumb append failed: {append_err}; journal re-read/fold failed: {re_read_err}. \
                         The repository is blocked pending manual reconciliation; mutation and GC remain disabled (H-2). \
                         This operation must not be reported as successful, and recovery cannot classify the transaction \
                         through the journal — do not retry blindly; inspect the journal first."
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Persists and re-verifies the target STAGING file BEFORE any refs publication.
///
/// M-1 ordering contract: no execution path may publish refs until this call has
/// returned Ok. The staging is written to tmp/txn/<txn_id>/project.json, fsynced,
/// re-read and hash-verified before returning. The `WorkingFileStaged` journal
/// breadcrumb is then emitted (fail-closed).
pub(crate) fn stage_target(
    repo: &Repository,
    txn_id: &str,
    bytes: &[u8],
    expected_hash: &str,
) -> io::Result<std::path::PathBuf> {
    let staging = crate::transaction::StagingManager::write_staging(&repo.root, txn_id, bytes, expected_hash)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, format!("staging write failed: {e}")))?;
    crate::transaction::StagingManager::read_staging(&staging, expected_hash)?;
    TransactionManager::note_stage(repo, txn_id, PublicationStage::WorkingFileStaged)?;
    Ok(staging)
}

/// Materializes the (previously staged) target into the working project file and
/// verifies the on-disk hash. Requires the staging to exist (M-1); returns Err
/// otherwise. When the working file does not exist, the desktop app owns its
/// creation and this is a verified no-op.
pub(crate) fn materialize_target(
    repo: &Repository,
    txn_id: &str,
    working_file: &std::path::Path,
    expected_hash: &str,
) -> io::Result<()> {
    if !working_file.exists() {
        return Ok(());
    }

    let staging = crate::transaction::StagingManager::staging_file_path(&repo.root, txn_id);
    if !staging.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Target staging missing at {staging:?} — refusing to complete publication"),
        ));
    }
    let temp = crate::transaction::StagingManager::working_temp_path(working_file, txn_id);
    crate::transaction::StagingManager::materialize_working_temp(&staging, &temp, expected_hash)?;
    crate::transaction::StagingManager::atomic_swap_working_file(&temp, working_file)?;
    note_stage_best_effort(repo, txn_id, PublicationStage::WorkingFileSwapped)?;

    let on_disk = fs::read(working_file)?;
    if sha256_hex(&on_disk) != expected_hash {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Working file verification failed after staged publication",
        ));
    }
    note_stage_best_effort(repo, txn_id, PublicationStage::Verified)?;
    Ok(())
}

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
    // RS-9: NaN/±inf would serialize to `null` and make the published HEAD
    // permanently undecodable; comparison-based validators never see it.
    finite_gate::validate_finite(project)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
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
mod m3_fault_injection_tests;

#[cfg(test)]
mod m4_branch_identity_tests;

#[cfg(test)]
mod m5_batch_a_fault_tests;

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
