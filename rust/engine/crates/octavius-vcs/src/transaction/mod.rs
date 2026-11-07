//! Transaction manager protecting VCS operations across references and project state (§10.8).
//!
//! Submodules:
//! - `types`: Core enums and snapshot data structures
//! - `intent`: Immutable `TransactionIntent` written once
//! - `event`: Append-only `TransactionEvent` journal (`.events.jsonl`)
//! - `view`: Derived `TransactionView` folded from event stream
//! - `staging`: Out-of-place staging object and atomic working-file swap
//! - `lock`: OS-level exclusive repository lock
//! - `recovery`: Step 0 / Step 1 crash recovery and post-publication resolution
//! - `manager`: High-level lifecycle coordinator

pub mod conflict;
pub mod event;
pub mod intent;
pub mod lock;
pub mod manager;
pub mod recovery;
pub mod staging;
pub mod types;
pub mod view;

pub use conflict::ConflictResolver;
pub use event::{TransactionEvent, TransactionEventKind};
pub use intent::TransactionIntent;
pub use lock::RepoLock;
pub use manager::{TransactionManager, TransactionRecord};
pub use recovery::RecoveryEngine;
pub use staging::StagingManager;
pub use types::{
    PostPublicationResolution, RecoveryPolicy, RefsManifestSnapshot, TransactionKind,
    TransactionStatus, TransactionType, WorkingSnapshot,
};
pub use view::TransactionView;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::Repository;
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

        // Verify intent is written and event journal has Pending
        let view = TransactionManager::load_view(&repo.root, &tx.tx_id).unwrap();
        assert_eq!(view.status, TransactionStatus::Pending);

        // 2. Rollback
        let rolled = TransactionManager::rollback(&repo, tx, "Test failure").unwrap();
        assert_eq!(rolled.status, TransactionStatus::RolledBack);

        // Verify folded view reflects RolledBack
        let view_after = TransactionManager::load_view(&repo.root, &rolled.tx_id).unwrap();
        assert_eq!(view_after.status, TransactionStatus::RolledBack);
    }
}
