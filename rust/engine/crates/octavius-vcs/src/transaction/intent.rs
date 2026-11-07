//! Immutable `TransactionIntent` written once per transaction (§10.8).
//!
//! Contradiction fix R43: TransactionIntent is strictly immutable and contains
//! NO mutable status and NO mutable `compensated_by_txn_id`. All status transitions
//! are append-only events.

use super::types::{
    RecoveryPolicy, RefsManifestSnapshot, TransactionKind, TransactionType, WorkingSnapshot,
};
use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransactionIntent {
    pub id: String,
    pub operation: TransactionType,
    pub before: WorkingSnapshot,
    pub target: WorkingSnapshot,
    pub target_project_staging_ref: String,
    pub target_project_hash: String,
    pub working_temp_ref: Option<String>,
    pub refs_generation_before: u64,
    pub refs_generation_target: u64,
    pub refs_before: RefsManifestSnapshot,
    pub refs_target: RefsManifestSnapshot,
    pub kind: TransactionKind,
    pub compensates_txn_id: Option<String>,
    pub recovery_policy: RecoveryPolicy,
    pub metadata: serde_json::Value,
    pub created_at_ms: i64,
}

impl TransactionIntent {
    /// Returns path to this transaction's intent JSON file on disk.
    pub fn intent_file_path(repo_root: &Path, txn_id: &str) -> PathBuf {
        repo_root.join("transactions").join(format!("{txn_id}.json"))
    }

    /// Writes the immutable intent to disk. Fails if the intent file already exists,
    /// guaranteeing an intent cannot be modified or rewritten in place.
    pub fn write_once(&self, repo_root: &Path) -> io::Result<()> {
        let dir = repo_root.join("transactions");
        fs::create_dir_all(&dir)?;

        let path = Self::intent_file_path(repo_root, &self.id);
        if path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("TransactionIntent '{}' already exists and cannot be overwritten", self.id),
            ));
        }

        let bytes = serde_json::to_vec_pretty(self)?;
        atomic_write(&path, &bytes)?;
        Ok(())
    }

    /// Loads an immutable intent from disk.
    pub fn load(repo_root: &Path, txn_id: &str) -> io::Result<Self> {
        if txn_id.is_empty() || txn_id.contains("..") || txn_id.contains('/') || txn_id.contains('\\') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Invalid txn_id '{txn_id}': path traversal characters rejected"),
            ));
        }
        let path = Self::intent_file_path(repo_root, txn_id);
        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("TransactionIntent not found at {:?}", path),
            ));
        }
        const MAX_INTENT_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
        let bytes = crate::repository::secure_path::read_bounded_bytes(
            repo_root,
            &path,
            MAX_INTENT_BYTES,
        )?;
        let intent: Self = serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Failed to parse TransactionIntent {}: {}", txn_id, e),
            )
        })?;
        Ok(intent)
    }
}
