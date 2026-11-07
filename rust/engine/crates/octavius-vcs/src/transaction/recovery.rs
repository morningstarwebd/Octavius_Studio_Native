//! Crash recovery engine conforming to §10.8 Step 0 and Step 1.
//!
//! Reconstructs transaction state solely by folding event journals over intents.
//! Resolves incomplete transactions deterministically without split-brain or data loss.

use super::event::{TransactionEvent, TransactionEventKind};
use super::staging::StagingManager;
use super::types::{PostPublicationResolution, RecoveryPolicy, TransactionKind, TransactionStatus};
use super::view::TransactionView;
use crate::canonical::sha256_hex;
use crate::repository::RefsManifest;
use std::fs;
use std::io;
use std::path::Path;

pub struct RecoveryEngine;

impl RecoveryEngine {
    /// Recovers a single transaction `T` per §10.8 Step 0 and Step 1.
    pub fn recover_transaction(
        repo_root: &Path,
        working_file_path: &Path,
        view: &TransactionView,
        all_views: &[TransactionView],
    ) -> io::Result<TransactionStatus> {
        if view.status.is_terminal() {
            return Ok(view.status);
        }

        // --- Step 0: Resolve compensation links first ---
        let comp_view = all_views.iter().find(|v| {
            v.intent.kind == TransactionKind::CompensatingRollback
                && v.intent.compensates_txn_id.as_deref() == Some(&view.intent.id)
        });

        if let Some(c) = comp_view {
            match c.status {
                TransactionStatus::Committed => {
                    let next_seq = view.last_seq + 1;
                    let event = TransactionEvent::new(
                        next_seq,
                        &view.intent.id,
                        TransactionEventKind::RolledBack,
                        None,
                        Some(c.intent.id.clone()),
                        Some("Compensated by committed rollback transaction".to_string()),
                    );
                    TransactionEvent::append(repo_root, &event)?;
                    StagingManager::clean_staging(repo_root, &view.intent.id);
                    return Ok(TransactionStatus::RolledBack);
                }
                TransactionStatus::Pending => {
                    // Resume compensation transaction
                    return Self::recover_transaction(repo_root, working_file_path, c, all_views);
                }
                TransactionStatus::Conflict | TransactionStatus::RecoveryRequired => {
                    // Both original and compensation remain blocked
                    return Ok(c.status);
                }
                TransactionStatus::RolledBack => {}
            }
        }

        // --- Step 1: No active compensation exists ---
        let manifest = RefsManifest::load(repo_root)?;
        let current_gen = manifest.generation;

        let working_hash = if working_file_path.exists() {
            let bytes = fs::read(working_file_path)?;
            sha256_hex(&bytes)
        } else {
            String::new()
        };

        let before_hash = &view.intent.before.working_project_hash;
        let target_hash = &view.intent.target_project_hash;
        let gen_before = view.intent.refs_generation_before;
        let gen_target = view.intent.refs_generation_target;

        // Case A: Working file == before && generation == gen_before
        if (working_hash == *before_hash || before_hash.is_empty()) && current_gen == gen_before {
            let next_seq = view.last_seq + 1;
            let event = TransactionEvent::new(
                next_seq,
                &view.intent.id,
                TransactionEventKind::RolledBack,
                None,
                None,
                Some("Recovered in place to pre-transaction state".to_string()),
            );
            TransactionEvent::append(repo_root, &event)?;
            StagingManager::clean_staging(repo_root, &view.intent.id);
            return Ok(TransactionStatus::RolledBack);
        }

        // Case B: Working file == target && generation == gen_target
        if !target_hash.is_empty() && working_hash == *target_hash && current_gen == gen_target {
            manifest.sync_projections(repo_root)?;
            let next_seq = view.last_seq + 1;
            let event = TransactionEvent::new(
                next_seq,
                &view.intent.id,
                TransactionEventKind::Committed,
                None,
                None,
                Some("Recovered forward to committed target state".to_string()),
            );
            TransactionEvent::append(repo_root, &event)?;
            StagingManager::clean_staging(repo_root, &view.intent.id);
            return Ok(TransactionStatus::Committed);
        }

        // Case C: Generation == gen_target but working file is still before (crash between step 8 and 9)
        if current_gen == gen_target && (working_hash == *before_hash || before_hash.is_empty()) {
            if view.intent.recovery_policy == RecoveryPolicy::CompleteTarget && !target_hash.is_empty() {
                let staging_path = StagingManager::staging_file_path(repo_root, &view.intent.id);
                if staging_path.exists() {
                    let staging_bytes = fs::read(&staging_path)?;
                    if sha256_hex(&staging_bytes) == *target_hash {
                        if let Ok(loaded) = octavius_format::decode(&staging_bytes) {
                            if crate::relationships::validate_project_relationships(&loaded.project).is_ok() {
                                let temp_path = StagingManager::working_temp_path(working_file_path, &view.intent.id);
                                StagingManager::materialize_working_temp(&staging_path, &temp_path, target_hash)?;
                                StagingManager::atomic_swap_working_file(&temp_path, working_file_path)?;
                                manifest.sync_projections(repo_root)?;

                                let next_seq = view.last_seq + 1;
                                let event = TransactionEvent::new(
                                    next_seq,
                                    &view.intent.id,
                                    TransactionEventKind::Committed,
                                    None,
                                    None,
                                    Some("Completed target installation from verified staging".to_string()),
                                );
                                TransactionEvent::append(repo_root, &event)?;
                                StagingManager::clean_staging(repo_root, &view.intent.id);
                                return Ok(TransactionStatus::Committed);
                            }
                        }
                    }
                }

                // Staging invalid or validation failed -> Conflict
                let next_seq = view.last_seq + 1;
                let event = TransactionEvent::new(
                    next_seq,
                    &view.intent.id,
                    TransactionEventKind::Conflict,
                    None,
                    None,
                    Some("Recovery conflict: target staging missing or invalid".to_string()),
                );
                TransactionEvent::append(repo_root, &event)?;
                return Ok(TransactionStatus::Conflict);
            } else {
                // Recovery policy is Rollback -> Execute CompensatingRollback at current_gen + 1
                return Self::execute_compensating_rollback(repo_root, working_file_path, view, current_gen);
            }
        }

        // Any unexpected generation discrepancy -> Conflict
        let next_seq = view.last_seq + 1;
        let event = TransactionEvent::new(
            next_seq,
            &view.intent.id,
            TransactionEventKind::Conflict,
            None,
            None,
            Some(format!(
                "Recovery conflict: generation {} not explained by transaction (before={}, target={})",
                current_gen, gen_before, gen_target
            )),
        );
        TransactionEvent::append(repo_root, &event)?;
        Ok(TransactionStatus::Conflict)
    }

    /// Publishes a CompensatingRollback transaction at `generation + 1`.
    fn execute_compensating_rollback(
        repo_root: &Path,
        _working_file_path: &Path,
        view: &TransactionView,
        current_gen: u64,
    ) -> io::Result<TransactionStatus> {
        let comp_txn_id = uuid::Uuid::new_v4().to_string();
        let new_gen = current_gen + 1;

        // Restore before manifest contents with monotonic new generation
        let mut comp_manifest = view.intent.refs_before.to_manifest(new_gen, Some(comp_txn_id.clone()));
        comp_manifest.save(repo_root, Some(current_gen))?;

        // Append Committed event for compensation
        let comp_event = TransactionEvent::new(
            1,
            &comp_txn_id,
            TransactionEventKind::Committed,
            Some(view.intent.id.clone()),
            None,
            Some("Compensating rollback committed at monotonic generation".to_string()),
        );
        TransactionEvent::append(repo_root, &comp_event)?;

        // Append RolledBack event on original transaction
        let orig_event = TransactionEvent::new(
            view.last_seq + 1,
            &view.intent.id,
            TransactionEventKind::RolledBack,
            None,
            Some(comp_txn_id),
            Some("Rolled back via compensating transaction".to_string()),
        );
        TransactionEvent::append(repo_root, &orig_event)?;

        StagingManager::clean_staging(repo_root, &view.intent.id);
        Ok(TransactionStatus::RolledBack)
    }

    /// Handles same-process post-publication failures per §10.8.
    pub fn resolve_post_publication_failure(
        repo_root: &Path,
        working_file_path: &Path,
        view: &TransactionView,
        failed_step: u32,
    ) -> PostPublicationResolution {
        if failed_step >= 9 {
            // Target working file was durably installed or attempted
            // Preferred resolution: Complete
            let staging_path = StagingManager::staging_file_path(repo_root, &view.intent.id);
            let temp_path = StagingManager::working_temp_path(working_file_path, &view.intent.id);
            if StagingManager::materialize_working_temp(&staging_path, &temp_path, &view.intent.target_project_hash).is_ok()
                && StagingManager::atomic_swap_working_file(&temp_path, working_file_path).is_ok()
            {
                let next_seq = view.last_seq + 1;
                let event = TransactionEvent::new(
                    next_seq,
                    &view.intent.id,
                    TransactionEventKind::Committed,
                    None,
                    None,
                    Some("Completed in same-process retry".to_string()),
                );
                let _ = TransactionEvent::append(repo_root, &event);
                StagingManager::clean_staging(repo_root, &view.intent.id);
                return PostPublicationResolution::Complete;
            }

            // Retry failed -> RecoveryRequired
            let next_seq = view.last_seq + 1;
            let event = TransactionEvent::new(
                next_seq,
                &view.intent.id,
                TransactionEventKind::RecoveryRequired,
                None,
                None,
                Some(format!("Post-publication failure at step {}: recovery required", failed_step)),
            );
            let _ = TransactionEvent::append(repo_root, &event);
            PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() }
        } else {
            // Step 8 succeeded but step 9 failed -> Compensate if possible
            if let Ok(manifest) = RefsManifest::load(repo_root) {
                if Self::execute_compensating_rollback(repo_root, working_file_path, view, manifest.generation).is_ok() {
                    return PostPublicationResolution::Compensate;
                }
            }

            let next_seq = view.last_seq + 1;
            let event = TransactionEvent::new(
                next_seq,
                &view.intent.id,
                TransactionEventKind::RecoveryRequired,
                None,
                None,
                Some("Post-publication compensation failure: recovery required".to_string()),
            );
            let _ = TransactionEvent::append(repo_root, &event);
            PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() }
        }
    }
}
