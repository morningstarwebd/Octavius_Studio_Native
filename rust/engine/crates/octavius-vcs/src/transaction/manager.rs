//! Transaction manager coordinating transaction lifecycle and crash recovery (§10.8).

use super::event::{TransactionEvent, TransactionEventKind};
use super::intent::TransactionIntent;
use super::recovery::RecoveryEngine;
use super::staging::StagingManager;
use super::types::{
    RecoveryPolicy, RefsManifestSnapshot, TransactionKind, TransactionStatus, TransactionType,
    WorkingSnapshot,
};
use super::view::TransactionView;
use crate::repository::{RefsManifest, Repository};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn default_pending_status() -> TransactionStatus {
    TransactionStatus::Pending
}

/// Backwards-compatible handle / record for existing operation call-sites.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionRecord {
    pub tx_id: String,
    pub op_type: TransactionType,
    #[serde(default = "default_pending_status")]
    pub status: TransactionStatus,
    pub created_at: i64,
    pub updated_at: i64,
    pub project_id: String,
    pub active_branch_before: String,
    pub active_branch_after: Option<String>,
    pub head_commit_before: Option<String>,
    pub head_commit_after: Option<String>,
    pub snapshot_hash_before: Option<String>,
    pub snapshot_hash_after: Option<String>,
    pub error_message: Option<String>,
    pub metadata: serde_json::Value,
}

pub struct TransactionManager;

impl TransactionManager {
    pub fn transactions_dir<P: AsRef<Path>>(repo: P) -> PathBuf {
        repo.as_ref().join("transactions")
    }

    pub fn tx_file_path<P: AsRef<Path>>(repo: P, tx_id: &str) -> PathBuf {
        TransactionIntent::intent_file_path(repo.as_ref(), tx_id)
    }

    /// Loads the derived `TransactionView` for `tx_id` by folding intent and events.
    pub fn load_view<P: AsRef<Path>>(repo: P, tx_id: &str) -> io::Result<TransactionView> {
        let repo_root = repo.as_ref();
        let intent = TransactionIntent::load(repo_root, tx_id)?;
        let events = TransactionEvent::read_journal(repo_root, tx_id)?;
        TransactionView::fold(&events, &intent)
    }

    /// Scans all transactions and derives their views by folding events over intent.
    pub fn scan_all_views<P: AsRef<Path>>(repo: P) -> io::Result<Vec<TransactionView>> {
        let repo_root = repo.as_ref();
        let dir = Self::transactions_dir(repo_root);
        if !dir.exists() {
            return Ok(Vec::new());
        }

        let mut views = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    // Try to load intent and fold
                    if let Ok(intent) = TransactionIntent::load(repo_root, stem) {
                        if let Ok(events) = TransactionEvent::read_journal(repo_root, stem) {
                            if let Ok(view) = TransactionView::fold(&events, &intent) {
                                views.push(view);
                            }
                        }
                    }
                }
            }
        }

        Ok(views)
    }

    /// Scans for transactions that are active or block state mutations.
    pub fn scan_active_views<P: AsRef<Path>>(repo: P) -> io::Result<Vec<TransactionView>> {
        let all = Self::scan_all_views(repo)?;
        Ok(all
            .into_iter()
            .filter(|v| v.status.blocks_mutations() || v.status == TransactionStatus::Pending)
            .collect())
    }

    /// Checks if any transaction is in `RecoveryRequired` or `Conflict` state,
    /// blocking mutating commands (§10.8, §15.12).
    pub fn check_recovery_required<P: AsRef<Path>>(repo: P) -> io::Result<()> {
        let active = Self::scan_active_views(repo)?;
        for v in active {
            if v.status.blocks_mutations() {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    format!("{:?}: transaction '{}' blocks state mutations", v.status, v.intent.id),
                ));
            }
        }
        Ok(())
    }

    /// Begins a full transaction conforming to §10.8 step 3.
    pub fn begin_full<P: AsRef<Path>>(repo: P, intent: TransactionIntent) -> io::Result<TransactionView> {
        let repo_root = repo.as_ref();
        Self::check_recovery_required(repo_root)?;
        intent.write_once(repo_root)?;
        let event = TransactionEvent::new(
            1,
            &intent.id,
            TransactionEventKind::Pending,
            intent.compensates_txn_id.clone(),
            None,
            None,
        );
        TransactionEvent::append(repo_root, &event)?;
        TransactionView::fold(&[event], &intent)
    }

    /// High-level begin for standard repository operations.
    pub fn begin(
        repo: &Repository,
        op_type: TransactionType,
        metadata: serde_json::Value,
    ) -> io::Result<TransactionRecord> {
        Self::check_recovery_required(&repo.root)?;

        let tx_id = uuid::Uuid::new_v4().to_string();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let active_branch = repo.get_head_branch()?;
        let head_commit = active_branch.head_commit_id.clone();
        let manifest = RefsManifest::load(&repo.root)?;
        let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

        let before = WorkingSnapshot {
            active_branch: Some(active_branch.id.clone()),
            head_commit: head_commit.clone(),
            working_project_hash: String::new(),
            dirty: false,
            journal_seq: 0,
        };
        let target = WorkingSnapshot {
            active_branch: Some(active_branch.id.clone()),
            head_commit: None,
            working_project_hash: String::new(),
            dirty: false,
            journal_seq: 1,
        };
        let intent = TransactionIntent {
            id: tx_id.clone(),
            operation: op_type,
            before,
            target,
            target_project_staging_ref: StagingManager::staging_ref(&tx_id),
            target_project_hash: String::new(),
            working_temp_ref: None,
            refs_generation_before: manifest.generation,
            refs_generation_target: manifest.generation + 1,
            refs_before: manifest_snap.clone(),
            refs_target: manifest_snap,
            kind: TransactionKind::Forward,
            compensates_txn_id: None,
            recovery_policy: RecoveryPolicy::Rollback,
            metadata: metadata.clone(),
            created_at_ms: now_ms,
        };

        intent.write_once(&repo.root)?;
        let event = TransactionEvent::new(1, &tx_id, TransactionEventKind::Pending, None, None, None);
        TransactionEvent::append(&repo.root, &event)?;

        Ok(TransactionRecord {
            tx_id,
            op_type,
            status: TransactionStatus::Pending,
            created_at: now_ms,
            updated_at: now_ms,
            project_id: repo.meta.project_id.clone(),
            active_branch_before: active_branch.id,
            active_branch_after: None,
            head_commit_before: head_commit,
            head_commit_after: None,
            snapshot_hash_before: None,
            snapshot_hash_after: None,
            error_message: None,
            metadata,
        })
    }

    /// Commits transaction by appending `Committed` event to journal.
    pub fn commit(
        repo: &Repository,
        mut record: TransactionRecord,
        branch_after: Option<String>,
        head_commit_after: Option<String>,
        snapshot_after: Option<String>,
    ) -> io::Result<TransactionRecord> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let events = TransactionEvent::read_journal(&repo.root, &record.tx_id).unwrap_or_default();
        let next_seq = events.last().map(|e| e.seq + 1).unwrap_or(2);
        let event = TransactionEvent::new(next_seq, &record.tx_id, TransactionEventKind::Committed, None, None, None);
        TransactionEvent::append(&repo.root, &event)?;
        StagingManager::clean_staging(&repo.root, &record.tx_id);

        record.status = TransactionStatus::Committed;
        record.updated_at = now_ms;
        record.active_branch_after = branch_after;
        record.head_commit_after = head_commit_after;
        record.snapshot_hash_after = snapshot_after;
        Ok(record)
    }

    /// Rolls back transaction by appending `RolledBack` event to journal.
    pub fn rollback(
        repo: &Repository,
        mut record: TransactionRecord,
        error_msg: &str,
    ) -> io::Result<TransactionRecord> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let _ = repo.set_head_branch(&record.active_branch_before);
        if let Some(prev_commit) = &record.head_commit_before {
            let _ = repo.update_branch_head(&record.active_branch_before, prev_commit, "tx_rollback", None);
        }

        let events = TransactionEvent::read_journal(&repo.root, &record.tx_id).unwrap_or_default();
        let next_seq = events.last().map(|e| e.seq + 1).unwrap_or(2);
        let event = TransactionEvent::new(
            next_seq,
            &record.tx_id,
            TransactionEventKind::RolledBack,
            None,
            None,
            Some(error_msg.to_string()),
        );
        TransactionEvent::append(&repo.root, &event)?;
        StagingManager::clean_staging(&repo.root, &record.tx_id);

        record.status = TransactionStatus::RolledBack;
        record.updated_at = now_ms;
        record.error_message = Some(error_msg.to_string());
        Ok(record)
    }

    /// Explicitly abandons a conflicted transaction.
    pub fn abandon_conflict(repo: &Repository, txn_id: &str) -> io::Result<()> {
        super::conflict::ConflictResolver::abandon_conflict(repo, txn_id)
    }

    /// Explicitly resolves a conflicted transaction with a validated target project.
    pub fn resolve_conflict(
        repo: &Repository,
        txn_id: &str,
        project: &octavius_core::model::Project,
    ) -> io::Result<()> {
        super::conflict::ConflictResolver::resolve_conflict(repo, txn_id, project)
    }

    /// Scans for uncommitted/pending transactions on startup and recovers repository state.
    pub fn recover_interrupted_transactions(repo: &Repository) -> io::Result<usize> {
        let working_path = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        let all_views = Self::scan_all_views(&repo.root)?;
        let mut recovered_count = 0;

        for view in &all_views {
            if !view.status.is_terminal() {
                let status = RecoveryEngine::recover_transaction(
                    &repo.root,
                    &working_path,
                    view,
                    &all_views,
                )?;
                if status.is_terminal() {
                    recovered_count += 1;
                }
            } else {
                StagingManager::clean_staging(&repo.root, &view.intent.id);
            }
        }

        Ok(recovered_count)
    }
}
