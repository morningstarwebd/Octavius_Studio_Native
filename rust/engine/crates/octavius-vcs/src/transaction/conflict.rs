//! Explicit recovery and resolution paths for Conflict and RecoveryRequired transactions (§10.8, §15.8).

use super::event::{TransactionEvent, TransactionEventKind};
use super::manager::TransactionManager;
use super::staging::StagingManager;
use super::types::TransactionStatus;
use crate::canonical::canonicalize_project;
use crate::repository::{RefsManifest, Repository};
use octavius_core::model::Project;
use std::fs;
use std::io;

pub struct ConflictResolver;

impl ConflictResolver {
    /// Explicitly abandons a conflicted transaction, restoring the pre-transaction state
    /// at a monotonic new generation (`generation + 1`) and cleaning up staging only afterward.
    pub fn abandon_conflict(repo: &Repository, txn_id: &str) -> io::Result<()> {
        let view = TransactionManager::load_view(&repo.root, txn_id)?;
        if !view.status.blocks_mutations() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Transaction '{txn_id}' is not in a blocking state ({:?})", view.status),
            ));
        }

        let manifest = RefsManifest::load(&repo.root)?;
        let current_gen = manifest.generation;
        let new_gen = current_gen + 1;

        // Restore refs_before with monotonic new generation
        let mut restored_manifest = view.intent.refs_before.to_manifest(new_gen, Some(format!("abandon_{txn_id}")));
        restored_manifest.save(&repo.root, Some(current_gen))?;

        // Restore working file if a recovery object or staging before exists
        let working_path = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        let recovery_path = repo.root.join("recovery").join(format!("before_{txn_id}.octavius"));
        if recovery_path.exists() {
            let bytes = fs::read(&recovery_path)?;
            let temp_path = StagingManager::working_temp_path(&working_path, &format!("abandon_{txn_id}"));
            fs::write(&temp_path, &bytes)?;
            StagingManager::atomic_swap_working_file(&temp_path, &working_path)?;
        }

        // Append Abandoned event to journal
        let next_seq = view.last_seq + 1;
        let event = TransactionEvent::new(
            next_seq,
            txn_id,
            TransactionEventKind::Abandoned,
            None,
            None,
            Some("Explicitly abandoned by user recovery".to_string()),
        );
        TransactionEvent::append(&repo.root, &event)?;

        // Staging is deleted ONLY AFTER state has been restored and marked terminal
        StagingManager::clean_staging(&repo.root, txn_id);
        Ok(())
    }

    /// Explicitly resolves a conflicted transaction by supplying the validated target project,
    /// completing target installation, advancing journal, and cleaning up staging.
    pub fn resolve_conflict(
        repo: &Repository,
        txn_id: &str,
        resolved_project: &Project,
    ) -> io::Result<()> {
        let view = TransactionManager::load_view(&repo.root, txn_id)?;
        if view.status != TransactionStatus::Conflict {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Transaction '{txn_id}' is not in Conflict state ({:?})", view.status),
            ));
        }

        // Validate relationship closure
        crate::relationships::validate_project_relationships(resolved_project)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("Invalid resolution: {}", e)))?;

        let (canonical_bytes, snap_hash) = canonicalize_project(resolved_project)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        // Write verified staging object
        let staging_path = StagingManager::write_staging(&repo.root, txn_id, &canonical_bytes, &snap_hash)?;
        let working_path = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        let temp_path = StagingManager::working_temp_path(&working_path, txn_id);

        StagingManager::materialize_working_temp(&staging_path, &temp_path, &snap_hash)?;
        StagingManager::atomic_swap_working_file(&temp_path, &working_path)?;

        let manifest = RefsManifest::load(&repo.root)?;
        manifest.sync_projections(&repo.root)?;

        // Append Resolved event to journal
        let next_seq = view.last_seq + 1;
        let event = TransactionEvent::new(
            next_seq,
            txn_id,
            TransactionEventKind::Resolved,
            None,
            None,
            Some("Explicitly resolved with validated target project".to_string()),
        );
        TransactionEvent::append(&repo.root, &event)?;

        StagingManager::clean_staging(&repo.root, txn_id);
        Ok(())
    }
}
