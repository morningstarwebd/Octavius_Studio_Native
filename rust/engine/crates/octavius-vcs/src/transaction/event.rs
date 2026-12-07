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
    RefsPublished,
    RefsTransitionPrepared,
    RefsTransitionApplied,
    RefsBeforeEvidence,
    WorkingFileStaged,
    WorkingFileSwapped,
    Verified,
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
    /// Explicit typed payload. `RefsTransitionPrepared`/`RefsTransitionApplied`
    /// carry evidence here (target_manifest_hash, target_generation,
    /// target_updated_by_txn, transitions list). Schema-additive and
    /// backward compatible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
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
            payload: None,
            timestamp_ms,
        }
    }

    /// Sets the typed event payload (builder for breadcrumbs).
    pub fn with_payload(mut self, payload: serde_json::Value) -> Self {
        self.payload = Some(payload);
        self
    }

    /// Path to this transaction's event journal.
    pub fn journal_file_path(repo_root: &Path, txn_id: &str) -> PathBuf {
        repo_root.join("transactions").join(format!("{txn_id}.events.jsonl"))
    }

    /// Appends an event to the journal, immediately flushing and syncing to disk.
    pub fn append(repo_root: &Path, event: &TransactionEvent) -> io::Result<()> {
        #[cfg(test)]
        if test_faults::take_append_failure(repo_root, event.kind) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "injected {:?} journal append failure at {:?}",
                    event.kind,
                    Self::journal_file_path(repo_root, &event.txn_id)
                ),
            ));
        }

        let dir = repo_root.join("transactions");
        fs::create_dir_all(&dir)?;

        let path = Self::journal_file_path(repo_root, &event.txn_id);
        let existed = path.exists();
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;

        let mut line = serde_json::to_vec(event)?;
        line.push(b'\n');

        file.write_all(&line)?;
        file.sync_data()?;
        // A newly created journal file is only durable once its directory entry
        // is durable too. On platforms where directory fsync is unsupported
        // (Windows) this is a documented no-op, so no stronger guarantee is
        // claimed there.
        if !existed {
            octavius_format::atomic::sync_dir(&dir);
        }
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

        #[cfg(test)]
        if test_faults::take_read_journal_failure(repo_root) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "injected journal read failure at {:?}",
                    Self::journal_file_path(repo_root, txn_id)
                ),
            ));
        }

        let path = Self::journal_file_path(repo_root, txn_id);
        if !path.exists() {
            return Ok(Vec::new());
        }

        const MAX_JOURNAL_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
        const MAX_JOURNAL_LINE_BYTES: usize = 64 * 1024; // 64 KiB
        const MAX_JOURNAL_EVENTS: usize = 100_000;

        let (file, opened_len) = crate::repository::secure_path::open_secure_file(
            repo_root,
            &path,
            MAX_JOURNAL_BYTES,
        )?;
        debug_assert!(opened_len <= MAX_JOURNAL_BYTES);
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

        // The file can grow between the open-time size check and this read. If
        // the bounded reader was exhausted exactly at its cap, the tail was
        // never seen: refuse rather than fold a silently truncated history.
        if reader.get_ref().limit() == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Journal at {:?} grew past the {MAX_JOURNAL_BYTES}-byte read bound while being read; \
                     refusing to fold a possibly truncated event history",
                    path
                ),
            ));
        }

        Ok(events)
    }
}

/// Test-only fault seam for `TransactionEvent::append` and `TransactionEvent::read_journal`.
/// Per-root, single-shot, parallel-test isolated. Compiled only under `#[cfg(test)]`.
#[cfg(test)]
pub(crate) mod test_faults {
    use super::TransactionEventKind;
    use std::path::Path;
    use std::sync::Mutex;

    static APPEND_FAILS: Mutex<Vec<(String, TransactionEventKind)>> = Mutex::new(Vec::new());
    static READ_FAILS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    pub fn arm_append_failure(repo_root: &Path, kind: TransactionEventKind) {
        APPEND_FAILS
            .lock()
            .unwrap()
            .push((repo_root.to_string_lossy().into_owned(), kind));
    }

    pub fn take_append_failure(repo_root: &Path, kind: TransactionEventKind) -> bool {
        let mut guard = APPEND_FAILS.lock().unwrap();
        let target = repo_root.to_string_lossy().into_owned();
        if let Some(pos) = guard.iter().position(|(r, k)| r == &target && *k == kind) {
            guard.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn arm_read_journal_failure(repo_root: &Path) {
        READ_FAILS
            .lock()
            .unwrap()
            .push(repo_root.to_string_lossy().into_owned());
    }

    pub fn take_read_journal_failure(repo_root: &Path) -> bool {
        let mut guard = READ_FAILS.lock().unwrap();
        let target = repo_root.to_string_lossy().into_owned();
        if let Some(pos) = guard.iter().position(|r| r == &target) {
            guard.remove(pos);
            true
        } else {
            false
        }
    }
}
