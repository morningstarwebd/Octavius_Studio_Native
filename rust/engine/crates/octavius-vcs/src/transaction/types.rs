//! Core types and snapshot structures for crash-safe transactions (§10.8).

use crate::repository::{BranchMeta, HeadRef, MilestoneMeta, RefsManifest, SafetyRef};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
    UpdateMilestone,
    DeleteMilestone,
    MigrationRewrite,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionKind {
    Forward,
    CompensatingRollback,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryPolicy {
    CompleteTarget,
    Rollback,
}

/// Typed publication stage of a transaction, folded from explicit stage events.
/// Stage events are diagnostic breadcrumbs; the journal remains the sole
/// authority for terminal status. Recovery never depends on stages.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "snake_case")]
pub enum PublicationStage {
    #[default]
    NotStarted,
    RefsPublished,
    WorkingFileStaged,
    WorkingFileSwapped,
    Verified,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Pending,
    Committed,
    RolledBack,
    Conflict,
    RecoveryRequired,
}

impl TransactionStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Committed | Self::RolledBack)
    }

    pub fn blocks_mutations(&self) -> bool {
        matches!(self, Self::Conflict | Self::RecoveryRequired)
    }
}

/// Snapshot of repository working state at a specific boundary.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct WorkingSnapshot {
    pub active_branch: Option<String>,
    pub head_commit: Option<String>,
    pub working_project_hash: String,
    pub dirty: bool,
    pub journal_seq: u64,
}

/// Canonical snapshot of `refs.json` (excluding generation & updated_by_txn).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RefsManifestSnapshot {
    pub head: HeadRef,
    pub branches: HashMap<String, Option<String>>,
    pub branch_meta: HashMap<String, BranchMeta>,
    pub milestones: HashMap<String, String>,
    pub milestone_meta: HashMap<String, MilestoneMeta>,
    pub safety: HashMap<String, SafetyRef>,
}

impl RefsManifestSnapshot {
    pub fn from_manifest(manifest: &RefsManifest) -> Self {
        Self {
            head: manifest.head.clone(),
            branches: manifest.branches.clone(),
            branch_meta: manifest.branch_meta.clone(),
            milestones: manifest.milestones.clone(),
            milestone_meta: manifest.milestone_meta.clone(),
            safety: manifest.safety.clone(),
        }
    }

    pub fn to_manifest(&self, generation: u64, updated_by_txn: Option<String>) -> RefsManifest {
        RefsManifest {
            format: "octavius.refs".to_string(),
            schema_version: 1,
            generation,
            head: self.head.clone(),
            branches: self.branches.clone(),
            branch_meta: self.branch_meta.clone(),
            milestones: self.milestones.clone(),
            milestone_meta: self.milestone_meta.clone(),
            safety: self.safety.clone(),
            updated_by_txn,
        }
    }
}

/// Outcome of post-publication error resolution (§10.8, §15.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostPublicationResolution {
    Complete,
    Compensate,
    RecoveryRequired { txn_id: String },
}
