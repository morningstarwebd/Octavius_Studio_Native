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

/// Serialises the "no unresolved transaction" check with intent creation in
/// this process. Cross-process exclusion remains the caller-held OS repository
/// lock (`RepoLock` is deliberately non-reentrant and is not acquired here).
static BEGIN_GUARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Journal failure AFTER a durable refs publication: the publication is the
/// committed state, so this error class must never route into compensation.
fn refs_published_commit_lost(tx_id: &str, what: &str, error: &dyn std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::Other,
        format!(
            "RefsPublishedCommitLost: refs were durably published but the {what} for transaction '{tx_id}': {error}. \
             Recovery must reconcile from the durable publication evidence; do not roll back."
        ),
    )
}

/// One transaction entry that could not be read or folded.
#[derive(Debug, Clone)]
pub struct TransactionCorruption {
    pub file: String,
    pub reason: String,
    /// The intent, when it was readable even though the journal was not. Lets
    /// recovery prove whether a corrupt entry is a compensation for a specific
    /// transaction instead of guessing.
    pub intent: Option<TransactionIntent>,
}

/// Complete transaction inventory: every foldable transaction plus every
/// unreadable one. Recovery uses this so one corrupt entry cannot hide
/// unrelated healthy transactions.
#[derive(Debug, Clone, Default)]
pub struct TransactionInventory {
    pub views: Vec<TransactionView>,
    pub corrupt: Vec<TransactionCorruption>,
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

    /// Scans all transactions once and separates foldable views from unreadable
    /// entries. This is the inventory for recovery: one corrupt journal must
    /// not hide unrelated healthy transactions.
    pub fn scan_inventory<P: AsRef<Path>>(repo: P) -> io::Result<TransactionInventory> {
        let repo_root = repo.as_ref();
        let dir = Self::transactions_dir(repo_root);
        let mut inventory = TransactionInventory::default();
        if !dir.exists() {
            return Ok(inventory);
        }

        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("<unreadable file name>")
                .to_string();
            let mut readable_intent: Option<TransactionIntent> = None;
            let loaded = (|| -> io::Result<TransactionView> {
                let stem = path.file_stem().and_then(|s| s.to_str()).ok_or_else(|| {
                    Self::corrupt_transaction_error(&file_name, "unreadable file name/stem")
                })?;
                let intent = TransactionIntent::load(repo_root, stem).map_err(|e| {
                    Self::corrupt_transaction_error(&file_name, &format!("intent unreadable: {e}"))
                })?;
                readable_intent = Some(intent.clone());
                let events = TransactionEvent::read_journal(repo_root, stem).map_err(|e| {
                    Self::corrupt_transaction_error(&file_name, &format!("journal unreadable: {e}"))
                })?;
                TransactionView::fold(&events, &intent).map_err(|e| {
                    Self::corrupt_transaction_error(&file_name, &format!("journal cannot be folded: {e}"))
                })
            })();
            match loaded {
                Ok(view) => inventory.views.push(view),
                Err(e) => inventory.corrupt.push(TransactionCorruption {
                    file: file_name,
                    reason: e.to_string(),
                    intent: readable_intent,
                }),
            }
        }

        Ok(inventory)
    }

    /// Fail-closed view of the inventory: refuses when ANY entry is unreadable.
    /// Mutation gates and GC roots use this; recovery uses `scan_inventory` so
    /// healthy transactions can still be reconciled first.
    pub fn scan_all_views<P: AsRef<Path>>(repo: P) -> io::Result<Vec<TransactionView>> {
        let inventory = Self::scan_inventory(repo)?;
        if let Some(corrupt) = inventory.corrupt.first() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                corrupt.reason.clone(),
            ));
        }
        Ok(inventory.views)
    }

    /// Diagnostic for unreadable transaction state. Blocks callers that use it
    /// to gate mutations or recovery; the message identifies the transaction.
    fn corrupt_transaction_error(file_name: &str, reason: &str) -> io::Error {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Unreadable transaction '{file_name}' in .octavius-vcs/transactions: {reason}. \
                 Repository state is not fully reconcilable; inspect or repair this entry \
                 before resuming work (it intentionally blocks mutations and GC)."
            ),
        )
    }

    /// Scans for transactions that are active or block state mutations.
    pub fn scan_active_views<P: AsRef<Path>>(repo: P) -> io::Result<Vec<TransactionView>> {
        let all = Self::scan_all_views(repo)?;
        Ok(all
            .into_iter()
            .filter(|v| v.status.blocks_mutations() || v.status == TransactionStatus::Pending)
            .collect())
    }

    /// Checks that no transaction is in `RecoveryRequired` or `Conflict` state,
    /// blocking mutating commands (§10.8, §15.12). Used where a pending
    /// transaction is legitimate (e.g. GC, which must still run and pin it).
    /// Corrupt entries also block, via the strict inventory.
    pub fn check_recovery_required<P: AsRef<Path>>(repo: P) -> io::Result<()> {
        let views = Self::scan_all_views(repo)?;
        if let Some(v) = views.into_iter().find(|v| v.status.blocks_mutations()) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "{:?}: transaction '{}' blocks state mutations",
                    v.status, v.intent.id
                ),
            ));
        }
        Ok(())
    }

    /// Checks that NO transaction is unresolved, including `Pending`.
    ///
    /// New mutations use this: a crashed or abandoned pending transaction can
    /// have partially published refs, so proceeding would let two transactions
    /// interleave on the same generation. Corrupt entries also block, via the
    /// strict inventory.
    pub fn check_no_unresolved_transaction<P: AsRef<Path>>(repo: P) -> io::Result<()> {
        let views = Self::scan_all_views(repo)?;
        if let Some(v) = views.into_iter().find(|v| !v.status.is_terminal()) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "{:?}: transaction '{}' blocks state mutations (unresolved; recover or resolve it first)",
                    v.status, v.intent.id
                ),
            ));
        }
        Ok(())
    }

    /// High-level begin for standard repository operations.
    ///
    /// `target_project_hash` is the SHA-256 of the project bytes the operation is
    /// about to install — `None` for operations that never touch the working file
    /// (reference-only mutations). `refs_generation_target` is always exactly
    /// `current_generation + 1` (single logical publication per operation).
    pub fn begin(
        repo: &Repository,
        op_type: TransactionType,
        metadata: serde_json::Value,
        target_project_hash: Option<String>,
    ) -> io::Result<TransactionRecord> {
        let _begin_guard = BEGIN_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        Self::check_no_unresolved_transaction(&repo.root)?;

        let tx_id = uuid::Uuid::new_v4().to_string();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let active_branch = repo.get_head_branch()?;
        let head_commit = active_branch.head_commit_id.clone();
        let manifest = RefsManifest::load(&repo.root)?;
        let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

        let working_path = repo
            .project_dir
            .join(format!("{}.octavius", repo.meta.project_id));
        // Fails closed: an existing-but-unreadable working file must never flow
        // into a transaction with a skipped before-image staging.
        let working_bytes = if working_path.exists() {
            Some(fs::read(&working_path).map_err(|e| {
                io::Error::new(
                    e.kind(),
                    format!("Failed to read the working file {working_path:?} for the before-image: {e}"),
                )
            })?)
        } else {
            None
        };
        let before_working_hash = working_bytes
            .as_ref()
            .map(|bytes| crate::canonical::sha256_hex(bytes))
            .unwrap_or_default();

        let before = WorkingSnapshot {
            active_branch: Some(active_branch.id.clone()),
            head_commit: head_commit.clone(),
            working_project_hash: before_working_hash.clone(),
            dirty: false,
            journal_seq: 0,
        };
        let target = WorkingSnapshot {
            active_branch: Some(active_branch.id.clone()),
            head_commit: None,
            working_project_hash: target_project_hash.clone().unwrap_or_default(),
            dirty: false,
            journal_seq: 1,
        };
        let intent = TransactionIntent {
            id: tx_id.clone(),
            operation: op_type,
            before,
            target,
            target_project_staging_ref: StagingManager::staging_ref(&tx_id),
            target_project_hash: target_project_hash.clone().unwrap_or_default(),
            working_temp_ref: None,
            refs_generation_before: manifest.generation,
            refs_generation_target: manifest.generation + 1,
            refs_before: manifest_snap.clone(),
            refs_target: manifest_snap,
            kind: TransactionKind::Forward,
            compensates_txn_id: None,
            recovery_policy: if target_project_hash.is_some() {
                RecoveryPolicy::CompleteTarget
            } else {
                RecoveryPolicy::Rollback
            },
            metadata: metadata.clone(),
            created_at_ms: now_ms,
        };

        intent.write_once(&repo.root)?;
        let event = TransactionEvent::new(1, &tx_id, TransactionEventKind::Pending, None, None, None);
        TransactionEvent::append(&repo.root, &event)?;

        // Begin-time durable publication evidence (M-5 Batch A): complete
        // before-image, persisted in the journal BEFORE any refs mutation,
        // exactly once per transaction. Recovery and classification read this
        // event — never the intent.
        let evidence = crate::transaction::RefsBeforeEvidence::from_manifest(&manifest)?;
        crate::transaction::RefsBeforeEvidence::journal(&repo.root, &tx_id, &evidence)?;

        // Persist the BEFORE image durably BEFORE returning to the operation,
        // so an interrupted compensation can always restore the pre-operation
        // working file. Optional only for absent working files.
        if let Some(bytes) = &working_bytes {
            if let Err(e) =
                StagingManager::write_before_staging(&repo.root, &tx_id, bytes, &before_working_hash)
            {
                StagingManager::clean_staging(&repo.root, &tx_id);
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    format!("Failed to persist BEFORE image for transaction {tx_id}: {e}"),
                ));
            }
        }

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

        let intent = TransactionIntent::load(&repo.root, &record.tx_id).map_err(|e| {
            refs_published_commit_lost(&record.tx_id, "intent could not be read to append Committed", &e)
        })?;
        let events = TransactionEvent::read_journal(&repo.root, &record.tx_id).map_err(|e| {
            refs_published_commit_lost(&record.tx_id, "journal could not be read to append Committed", &e)
        })?;
        let view = TransactionView::fold(&events, &intent).map_err(|e| {
            refs_published_commit_lost(&record.tx_id, "journal could not be folded to append Committed", &e)
        })?;
        if view.status.is_terminal() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Transaction '{}' is already {:?}; refusing to append Committed",
                    record.tx_id, view.status
                ),
            ));
        }
        let next_seq = events.last().map(|e| e.seq + 1).unwrap_or(2);
        let event = TransactionEvent::new(next_seq, &record.tx_id, TransactionEventKind::Committed, None, None, None);
        // The publication already landed durably inside the publishing path.
        // A journal failure here must NEVER be treated as "the operation can be
        // rolled back" — the durable publication is the committed state; the
        // journal is a record, not a gate. Mark the failure class so
        // compensation cannot consume it.
        if let Err(e) = TransactionEvent::append(&repo.root, &event) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "RefsPublishedCommitLost: refs were durably published but Committed could not be journaled for transaction '{}': {e}. \
                     Recovery must reconcile from the durable publication evidence; do not roll back.",
                    record.tx_id
                ),
            ));
        }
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

        // Deliberately NO reference publication here (compensation restores them
        // explicitly). Fail-closed on journal failure, never swallow.
        let events = TransactionEvent::read_journal(&repo.root, &record.tx_id)?;
        let intent = TransactionIntent::load(&repo.root, &record.tx_id)?;
        let view = TransactionView::fold(&events, &intent)?;
        if view.status.is_terminal() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Transaction '{}' is already {:?}; refusing to append RolledBack",
                    record.tx_id, view.status
                ),
            ));
        }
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

    /// Appends a typed publication-stage event to `txn_id`'s journal.
    ///
    /// Publication-stage breadcrumbs are BEST-EFFORT. A breadcrumb is a
    /// diagnostic aid for operators, never a condition of correctness — the
    /// journal fold never depends on them for terminal status, and recovery
    /// classifies from durable state only (refs generation, working-file hash,
    /// staged bytes). Callers still receive the breadcrumb failure as an Err,
    /// but publication call-sites treat it as non-fatal.
    pub fn note_stage(
        repo: &Repository,
        txn_id: &str,
        stage: super::types::PublicationStage,
    ) -> io::Result<()> {
        let events = TransactionEvent::read_journal(&repo.root, txn_id)?;
        let next_seq = events.last().map(|e| e.seq + 1).unwrap_or(2);
        let kind = match stage {
            super::types::PublicationStage::RefsPublished => TransactionEventKind::RefsPublished,
            super::types::PublicationStage::WorkingFileStaged => TransactionEventKind::WorkingFileStaged,
            super::types::PublicationStage::WorkingFileSwapped => TransactionEventKind::WorkingFileSwapped,
            super::types::PublicationStage::Verified => TransactionEventKind::Verified,
            super::types::PublicationStage::NotStarted => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Cannot emit publication stage NotStarted",
                ))
            }
        };
        TransactionEvent::append(
            &repo.root,
            &TransactionEvent::new(next_seq, txn_id, kind, None, None, None),
        )
    }

    /// Appends an arbitrary event kind to `txn_id`'s journal with the next free
    /// sequence. Fail-closed: journal read/append failures propagate.
    fn append_kind(
        repo: &Repository,
        txn_id: &str,
        kind: TransactionEventKind,
        compensates_txn_id: Option<String>,
        compensated_by_txn_id: Option<String>,
        note: Option<String>,
    ) -> io::Result<()> {
        let events = TransactionEvent::read_journal(&repo.root, txn_id)?;
        let next_seq = events.last().map(|e| e.seq + 1).unwrap_or(2);
        TransactionEvent::append(
            &repo.root,
            &TransactionEvent::new(next_seq, txn_id, kind, compensates_txn_id, compensated_by_txn_id, note),
        )
    }

    /// Records that compensation of `txn_id` has begun (BEFORE any refs mutation).
    pub fn note_compensation_started(repo: &Repository, txn_id: &str) -> io::Result<()> {
        Self::append_kind(repo, txn_id, TransactionEventKind::CompensationStarted, None, None, None)
    }

    /// Records that compensation of `txn_id` completed (refs + working file restored).
    pub fn note_compensation_completed(repo: &Repository, txn_id: &str) -> io::Result<()> {
        Self::append_kind(
            repo,
            txn_id,
            TransactionEventKind::CompensationCompleted,
            None,
            None,
            Some("Compensation restored the pre-operation refs and working state".to_string()),
        )
    }

    /// Records an unrecoverable compensation outcome. The transaction blocks all
    /// mutations until explicitly reconciled — this is the required H-4 signal,
    /// never swallowed and never auto-resolved by the recovery engine.
    pub fn append_recovery_required(repo: &Repository, txn_id: &str, note: &str) -> io::Result<()> {
        Self::append_kind(
            repo,
            txn_id,
            TransactionEventKind::RecoveryRequired,
            None,
            None,
            Some(note.to_string()),
        )
    }

    /// Aborts a `Pending` transaction whose commit never happened, without
    /// touching references. Used when even journaling during failure is impossible.
    pub fn mark_recovery_required_orphaned(repo: &Repository, txn_id: &str, note: &str) -> io::Result<()> {
        Self::append_recovery_required(repo, txn_id, note)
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
    ///
    /// Healthy transactions are recovered even when another entry is corrupt;
    /// the corrupt entries are then reported as a blocking error. One damaged
    /// journal must not prevent unrelated valid transactions from converging.
    pub fn recover_interrupted_transactions(repo: &Repository) -> io::Result<usize> {
        let working_path = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id));
        let inventory = Self::scan_inventory(&repo.root)?;
        let all_views = &inventory.views;
        let mut recovered_count = 0;

        for view in all_views {
            if !view.status.is_terminal() {
                let status = RecoveryEngine::recover_transaction(
                    &repo.root,
                    &working_path,
                    view,
                    all_views,
                )?;
                if status.is_terminal() {
                    recovered_count += 1;
                }
            } else {
                StagingManager::clean_staging(&repo.root, &view.intent.id);
            }
        }

        if let Some(corrupt) = inventory.corrupt.first() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{} (and {} other unreadable transaction entries); healthy transactions were \
                     recovered first, but the repository remains blocked until the unreadable \
                     entries are repaired",
                    corrupt.reason,
                    inventory.corrupt.len().saturating_sub(1)
                ),
            ));
        }

        Ok(recovered_count)
    }
}
