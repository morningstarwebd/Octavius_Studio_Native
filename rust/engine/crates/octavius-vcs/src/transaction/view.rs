//! Derived `TransactionView` computed by folding append-only events over intent (§10.8).
//!
//! Replaying the journal is deterministic and idempotent.
//! No code reads status directly from disk; status is always folded from the event stream.

use super::event::{TransactionEvent, TransactionEventKind};
use super::intent::TransactionIntent;
use super::types::{PublicationStage, TransactionStatus};
use std::io;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionView {
    pub intent: TransactionIntent,
    pub status: TransactionStatus,
    pub publication_stage: PublicationStage,
    pub compensation_started: bool,
    pub compensation_completed: bool,
    pub compensated_by_txn_id: Option<String>,
    pub compensation_of: Option<String>,
    pub last_seq: u64,
}

impl TransactionView {
    /// Folds an event stream over the immutable intent.
    pub fn fold(events: &[TransactionEvent], intent: &TransactionIntent) -> io::Result<Self> {
        let mut status = TransactionStatus::Pending;
        let mut publication_stage = PublicationStage::NotStarted;
        let mut compensation_started = false;
        let mut compensation_completed = false;
        let mut compensated_by_txn_id = None;
        let mut compensation_of = intent.compensates_txn_id.clone();
        let mut last_seq = 0u64;

        for event in events {
            if event.txn_id != intent.id {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Journal event txn_id '{}' mismatch with intent '{}'",
                        event.txn_id, intent.id
                    ),
                ));
            }

            // Verify seq monotonicity (duplicate seq allowed only for idempotent duplicate events)
            if event.seq < last_seq {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Non-monotonic sequence in transaction journal: {} < {}",
                        event.seq, last_seq
                    ),
                ));
            }
            last_seq = event.seq;

            match event.kind {
                TransactionEventKind::Pending => {
                    status = TransactionStatus::Pending;
                }
                TransactionEventKind::Committed => {
                    status = TransactionStatus::Committed;
                }
                TransactionEventKind::RolledBack => {
                    status = TransactionStatus::RolledBack;
                    if let Some(ref comp) = event.compensated_by_txn_id {
                        compensated_by_txn_id = Some(comp.clone());
                    }
                }
                TransactionEventKind::Conflict => {
                    status = TransactionStatus::Conflict;
                }
                TransactionEventKind::RecoveryRequired => {
                    status = TransactionStatus::RecoveryRequired;
                }
                TransactionEventKind::Resolved => {
                    status = TransactionStatus::Committed;
                }
                TransactionEventKind::Abandoned => {
                    status = TransactionStatus::RolledBack;
                }
                TransactionEventKind::CompensationStarted => {
                    compensation_started = true;
                    if let Some(ref orig) = event.compensates_txn_id {
                        compensation_of = Some(orig.clone());
                    }
                }
                TransactionEventKind::CompensationCompleted => {
                    compensation_completed = true;
                    if let Some(ref comp) = event.compensated_by_txn_id {
                        compensated_by_txn_id = Some(comp.clone());
                    }
                    if let Some(ref orig) = event.compensates_txn_id {
                        compensation_of = Some(orig.clone());
                    }
                }
                TransactionEventKind::RefsBeforeEvidence => {
                    // Persistent evidence — no fold semantics.
                }
                TransactionEventKind::RefsTransitionPrepared => {
                    // Evidence breadcrumb — no fold semantics; publication facts come from refs.
                    publication_stage = publication_stage.max(PublicationStage::RefsPublished);
                }
                TransactionEventKind::RefsTransitionApplied => {
                    // Audit breadcrumb after publication — no fold semantics.
                    publication_stage = publication_stage.max(PublicationStage::RefsPublished);
                }
                TransactionEventKind::RefsPublished => {
                    publication_stage = publication_stage.max(PublicationStage::RefsPublished);
                }
                TransactionEventKind::WorkingFileStaged => {
                    publication_stage = publication_stage.max(PublicationStage::WorkingFileStaged);
                }
                TransactionEventKind::WorkingFileSwapped => {
                    publication_stage = publication_stage.max(PublicationStage::WorkingFileSwapped);
                }
                TransactionEventKind::Verified => {
                    publication_stage = publication_stage.max(PublicationStage::Verified);
                }
            }
        }

        Ok(Self {
            intent: intent.clone(),
            status,
            publication_stage,
            compensation_started,
            compensation_completed,
            compensated_by_txn_id,
            compensation_of,
            last_seq,
        })
    }
}
