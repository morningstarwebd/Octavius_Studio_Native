//! Append-only `TransactionEvent` journal (§10.8).
//!
//! Stored one line per event in `.octavius-vcs/transactions/<txn_id>.events.jsonl`.
//! The journal is strictly append-only and provides the sole authority for status changes.

use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionEventKind {
    Pending,
    Committed,
    RolledBack,
    Conflict,
    RecoveryRequired,
    Resolved,
    Abandoned,
    CompensationStarted,
    CompensationCompleted,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransactionEvent {
    pub seq: u64,
    pub txn_id: String,
    pub kind: TransactionEventKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensates_txn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compensated_by_txn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub timestamp_ms: i64,
}

impl TransactionEvent {
    pub fn new(
        seq: u64,
        txn_id: &str,
        kind: TransactionEventKind,
        compensates_txn_id: Option<String>,
        compensated_by_txn_id: Option<String>,
        note: Option<String>,
    ) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        Self {
            seq,
            txn_id: txn_id.to_string(),
            kind,
            compensates_txn_id,
            compensated_by_txn_id,
            note,
            timestamp_ms,
        }
    }

    /// Path to this transaction's event journal.
    pub fn journal_file_path(repo_root: &Path, txn_id: &str) -> PathBuf {
        repo_root.join("transactions").join(format!("{txn_id}.events.jsonl"))
    }

    /// Appends an event to the journal, immediately flushing and syncing to disk.
    pub fn append(repo_root: &Path, event: &TransactionEvent) -> io::Result<()> {
        let dir = repo_root.join("transactions");
        fs::create_dir_all(&dir)?;

        let path = Self::journal_file_path(repo_root, &event.txn_id);
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;

        let mut line = serde_json::to_vec(event)?;
        line.push(b'\n');

        file.write_all(&line)?;
        file.sync_data()?;
        Ok(())
    }

    /// Reads all events from a transaction's journal file in order.
    /// If any non-empty line cannot be parsed, returns an `InvalidData` I/O error
    /// so recovery can handle truncated or corrupted journals fail-closed.
    pub fn read_journal(repo_root: &Path, txn_id: &str) -> io::Result<Vec<Self>> {
        if txn_id.is_empty() || txn_id.contains("..") || txn_id.contains('/') || txn_id.contains('\\') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Invalid txn_id '{txn_id}': path traversal characters rejected"),
            ));
        }

        let path = Self::journal_file_path(repo_root, txn_id);
        if !path.exists() {
            return Ok(Vec::new());
        }

        const MAX_JOURNAL_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
        const MAX_JOURNAL_LINE_BYTES: usize = 64 * 1024; // 64 KiB
        const MAX_JOURNAL_EVENTS: usize = 100_000;

        let (file, _) = crate::repository::secure_path::open_secure_file(
            repo_root,
            &path,
            MAX_JOURNAL_BYTES,
        )?;
        let mut reader = BufReader::new(file.take(MAX_JOURNAL_BYTES + 1));
        let mut events = Vec::new();
        let mut idx = 0;

        while let Some(line) = crate::repository::secure_path::read_bounded_line(&mut reader, MAX_JOURNAL_LINE_BYTES)? {
            idx += 1;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let event: Self = serde_json::from_str(trimmed).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Corrupted journal at {:?} line {}: {} (raw: '{}')",
                        path,
                        idx,
                        e,
                        trimmed
                    ),
                )
            })?;
            if events.len() >= MAX_JOURNAL_EVENTS {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Journal exceeds maximum limit of {MAX_JOURNAL_EVENTS} events"),
                ));
            }
            events.push(event);
        }

        Ok(events)
    }
}
