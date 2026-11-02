//! Transaction manager protecting VCS operations across references and project state.
//!
//! Covers:
//! - Save Version
//! - Switch Branch
//! - Restore Version
//! - Combine Branches (Merge)
//! - Cherry-pick
//! - Revert
//! - Rollback
//!
//! Stores unique transaction records in `.octavius-vcs/transactions/tx_<uuid>.json`
//! and provides crash recovery for uncommitted / interrupted transactions.

use crate::repository::Repository;
use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionType {
    SaveVersion,
    SwitchBranch,
    RestoreVersion,
    CombineBranches,
    CherryPick,
    RevertCommit,
    RollbackBranch,
    CreateBranch,
    CreateMilestone,
    DeleteMilestone,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Pending,
    Committed,
    Failed,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionRecord {
    pub tx_id: String,
    pub op_type: TransactionType,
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
    /// Directory where transactions are stored.
    pub fn transactions_dir(repo: &Repository) -> PathBuf {
        repo.root.join("transactions")
    }

    /// Generates file path for a transaction.
    pub fn tx_file_path(repo: &Repository, tx_id: &str) -> PathBuf {
        Self::transactions_dir(repo).join(format!("tx_{tx_id}.json"))
    }

    /// Begins a new transaction in `Pending` status.
    pub fn begin(
        repo: &Repository,
        op_type: TransactionType,
        metadata: serde_json::Value,
    ) -> io::Result<TransactionRecord> {
        let dir = Self::transactions_dir(repo);
        fs::create_dir_all(&dir)?;

        let tx_id = uuid::Uuid::new_v4().to_string();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let active_branch = repo.get_head_branch()?;
        let head_commit = active_branch.head_commit_id;

        let record = TransactionRecord {
            tx_id: tx_id.clone(),
            op_type,
            status: TransactionStatus::Pending,
            created_at: now,
            updated_at: now,
            project_id: repo.meta.project_id.clone(),
            active_branch_before: active_branch.id,
            active_branch_after: None,
            head_commit_before: head_commit,
            head_commit_after: None,
            snapshot_hash_before: None,
            snapshot_hash_after: None,
            error_message: None,
            metadata,
        };

        let json = serde_json::to_string_pretty(&record)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let path = Self::tx_file_path(repo, &tx_id);
        atomic_write(&path, json.as_bytes())?;

        Ok(record)
    }

    /// Commits the transaction and updates its status to `Committed`.
    pub fn commit(
        repo: &Repository,
        mut record: TransactionRecord,
        branch_after: Option<String>,
        head_commit_after: Option<String>,
        snapshot_after: Option<String>,
    ) -> io::Result<TransactionRecord> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        record.status = TransactionStatus::Committed;
        record.updated_at = now;
        record.active_branch_after = branch_after;
        record.head_commit_after = head_commit_after;
        record.snapshot_hash_after = snapshot_after;

        let json = serde_json::to_string_pretty(&record)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let path = Self::tx_file_path(repo, &record.tx_id);
        atomic_write(&path, json.as_bytes())?;

        Ok(record)
    }

    /// Fails and rolls back the transaction.
    pub fn rollback(
        repo: &Repository,
        mut record: TransactionRecord,
        error_msg: &str,
    ) -> io::Result<TransactionRecord> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        // Restore HEAD pointer and branch ref if they were altered
        let _ = repo.set_head_branch(&record.active_branch_before);
        if let Some(prev_commit) = &record.head_commit_before {
            let _ = repo.update_branch_head(&record.active_branch_before, prev_commit, "tx_rollback", None);
        }

        record.status = TransactionStatus::RolledBack;
        record.updated_at = now;
        record.error_message = Some(error_msg.to_string());

        let json = serde_json::to_string_pretty(&record)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let path = Self::tx_file_path(repo, &record.tx_id);
        atomic_write(&path, json.as_bytes())?;

        Ok(record)
    }

    /// Scans for uncommitted/pending transactions on startup and recovers repository state.
    pub fn recover_interrupted_transactions(repo: &Repository) -> io::Result<usize> {
        let dir = Self::transactions_dir(repo);
        if !dir.exists() {
            return Ok(0);
        }

        let mut recovered_count = 0;

        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(bytes) = fs::read(&path) {
                    if let Ok(mut record) = serde_json::from_slice::<TransactionRecord>(&bytes) {
                        if record.status == TransactionStatus::Pending {
                            // Recover pending transaction by reverting pointers to `before` state
                            let _ = repo.set_head_branch(&record.active_branch_before);
                            if let Some(prev_head) = &record.head_commit_before {
                                let _ = repo
                                    .update_branch_head(&record.active_branch_before, prev_head, "recovery_rollback", None);
                            }

                            record.status = TransactionStatus::RolledBack;
                            record.error_message =
                                Some("Interrupted during execution; safely rolled back".to_string());
                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_millis() as i64;
                            record.updated_at = now;

                            if let Ok(json) = serde_json::to_string_pretty(&record) {
                                let _ = atomic_write(&path, json.as_bytes());
                            }
                            recovered_count += 1;
                        }
                    }
                }
            }
        }

        Ok(recovered_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn transaction_lifecycle_and_rollback() {
        let dir = tempdir().unwrap();
        let repo = Repository::open_or_init(dir.path(), "test_proj").unwrap();

        // 1. Begin
        let tx = TransactionManager::begin(
            &repo,
            TransactionType::SaveVersion,
            serde_json::json!({"test": true}),
        )
        .unwrap();
        assert_eq!(tx.status, TransactionStatus::Pending);

        // 2. Rollback
        let rolled = TransactionManager::rollback(&repo, tx, "Test failure").unwrap();
        assert_eq!(rolled.status, TransactionStatus::RolledBack);
        assert_eq!(rolled.error_message.as_deref(), Some("Test failure"));
    }
}
