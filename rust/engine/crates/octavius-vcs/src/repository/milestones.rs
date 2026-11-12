//! Milestone reference management conforming to Â§10.1, Â§10.6, and Invariant I16.

use crate::objects::MilestoneRef;
use super::refs_manifest::{MilestoneMeta, RefsManifest};
use super::Repository;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn create_milestone(
    repo_root: &Path,
    commit_id: &str,
    name: &str,
    protected: bool,
    description: Option<&str>,
) -> io::Result<MilestoneRef> {
    create_milestone_with_tags(repo_root, commit_id, name, protected, description, Vec::new())
}

/// Publication-funnel helper for milestone mutations (M-5 Batch A): applies the
/// caller's milestone change to one manifest value, journals target evidence
/// BEFORE publication, bumps the generation exactly once, sets `updated_by_txn`,
/// and CAS-refuses any manifest that drifted. `before_evidence` is `Some` for
/// guarded (journaled) callers and `None` for untracked helpers; both fail
/// closed on drift. The `transitions` entry's `after` is a typed hint only —
/// publication classification consumes `target_manifest_hash` from the
/// Prepared payload, never the transition bodies.
fn publish_milestone_transition(
    repo_root: &Path,
    before: RefsManifest,
    before_evidence: Option<&crate::transaction::RefsBeforeEvidence>,
    tx_id: &str,
    op: &str,
    target_ref: serde_json::Value,
    apply: impl FnOnce(&mut RefsManifest),
) -> std::io::Result<()> {
    let transitions = vec![crate::transaction::RefsTransition {
        transition_id: crate::transaction::refs_transition_id(),
        transition_index: 0,
        op: op.to_string(),
        r#ref: target_ref.clone(),
        before: before.to_value(),
        after: target_ref,
    }];
    crate::transaction::refs_publication::publish_refs_transitions_path(
        repo_root,
        tx_id,
        before,
        transitions,
        before_evidence,
        apply,
    )
}

/// Create a milestone. Untracked (evidence-free) API surface; journaled via
/// `publish_refs_transitions_path` with no before-image check. The guarded
/// wrappers call `create_milestone_guarded_inner` with their transaction
/// evidence instead.
pub fn create_milestone_with_tags(
    repo_root: &Path,
    commit_id: &str,
    name: &str,
    protected: bool,
    description: Option<&str>,
    tags: Vec<String>,
) -> io::Result<MilestoneRef> {
    create_milestone_inner(
        repo_root,
        "untracked_milestone_create",
        None,
        commit_id,
        name,
        protected,
        description,
        tags,
    )
}

pub(crate) fn create_milestone_inner(
    repo_root: &Path,
    tx_id: &str,
    before_evidence: Option<&crate::transaction::RefsBeforeEvidence>,
    commit_id: &str,
    name: &str,
    protected: bool,
    description: Option<&str>,
    tags: Vec<String>,
) -> io::Result<MilestoneRef> {
    let id = uuid::Uuid::new_v4().to_string();
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    let manifest = RefsManifest::load(repo_root)?;
    let meta = MilestoneMeta {
        name: name.to_string(),
        description: description.map(|s| s.to_string()),
        created_at: now_ms,
        protected,
        tags,
    };
    let id_clone = id.clone();
    let commit_id_clone = commit_id.to_string();
    let meta_clone = meta.clone();
    publish_milestone_transition(
        repo_root,
        manifest,
        before_evidence,
        tx_id,
        "milestone_create",
        serde_json::json!({ "milestone_id": id, "commit_id": commit_id }),
        |m| {
            m.milestones.insert(id_clone.clone(), commit_id_clone.clone());
            m.milestone_meta.insert(id_clone.clone(), meta_clone.clone());
        },
    )?;

    Ok(MilestoneRef {
        id: id.clone(),
        name: name.to_string(),
        commit_id: commit_id.to_string(),
        created_at: now_ms,
        protected,
        description: description.map(|s| s.to_string()),
    })
}

pub fn update_milestone(
    repo_root: &Path,
    milestone_id: &str,
    name: Option<&str>,
    description: Option<&str>,
    protected: Option<bool>,
    tags: Option<Vec<String>>,
) -> io::Result<MilestoneRef> {
    update_milestone_inner(
        repo_root,
        "untracked_milestone_update",
        None,
        milestone_id,
        name,
        description,
        protected,
        tags,
    )
}

pub(crate) fn update_milestone_inner(
    repo_root: &Path,
    tx_id: &str,
    before_evidence: Option<&crate::transaction::RefsBeforeEvidence>,
    milestone_id: &str,
    name: Option<&str>,
    description: Option<&str>,
    protected: Option<bool>,
    tags: Option<Vec<String>>,
) -> io::Result<MilestoneRef> {
    let manifest = RefsManifest::load(repo_root)?;
    let commit_id = manifest
        .milestones
        .get(milestone_id)
        .cloned()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Milestone '{milestone_id}' not found"),
            )
        })?;

    let meta = manifest
        .milestone_meta
        .get(milestone_id)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Milestone metadata for '{milestone_id}' not found"),
            )
        })?;

    let mut updated_meta = meta.clone();
    if let Some(n) = name {
        updated_meta.name = n.to_string();
    }
    if let Some(d) = description {
        updated_meta.description = Some(d.to_string());
    }
    if let Some(p) = protected {
        updated_meta.protected = p;
    }
    if let Some(t) = tags {
        updated_meta.tags = t;
    }

    let mid = milestone_id.to_string();
    let mclone = updated_meta.clone();
    publish_milestone_transition(
        repo_root,
        manifest,
        before_evidence,
        tx_id,
        "milestone_update",
        serde_json::json!({ "milestone_id": milestone_id }),
        |m| {
            m.milestone_meta.insert(mid.clone(), mclone.clone());
        },
    )?;

    Ok(MilestoneRef {
        id: milestone_id.to_string(),
        name: updated_meta.name,
        commit_id,
        created_at: updated_meta.created_at,
        protected: updated_meta.protected,
        description: updated_meta.description,
    })
}

pub fn unprotect_milestone(repo_root: &Path, milestone_id: &str) -> io::Result<MilestoneRef> {
    update_milestone(repo_root, milestone_id, None, None, Some(false), None)
}

pub fn delete_milestone(repo_root: &Path, milestone_id: &str) -> io::Result<()> {
    delete_milestone_inner(repo_root, "untracked_milestone_delete", None, milestone_id)
}

pub(crate) fn delete_milestone_inner(
    repo_root: &Path,
    tx_id: &str,
    before_evidence: Option<&crate::transaction::RefsBeforeEvidence>,
    milestone_id: &str,
) -> io::Result<()> {
    let manifest = RefsManifest::load(repo_root)?;
    // Preserve invariant I16: refuse to delete protected milestones BEFORE any publication.
    if let Some(meta) = manifest.milestone_meta.get(milestone_id) {
        if meta.protected {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Invariant I16: Cannot delete protected milestone '{milestone_id}' ({})", meta.name),
            ));
        }
    }
    if !manifest.milestones.contains_key(milestone_id) {
        return Ok(());
    }
    let mid = milestone_id.to_string();
    publish_milestone_transition(
        repo_root,
        manifest,
        before_evidence,
        tx_id,
        "milestone_delete",
        serde_json::json!({ "milestone_id": milestone_id }),
        |m| {
            m.milestones.remove(&mid);
            m.milestone_meta.remove(&mid);
        },
    )
}

pub fn list_milestones(repo_root: &Path) -> io::Result<Vec<MilestoneRef>> {
    let manifest = RefsManifest::load(repo_root)?;
    let mut list = Vec::new();
    for (id, commit_id) in &manifest.milestones {
        let meta = manifest.milestone_meta.get(id);
        list.push(MilestoneRef {
            id: id.clone(),
            name: meta.map(|m| m.name.clone()).unwrap_or_default(),
            commit_id: commit_id.clone(),
            created_at: meta.map(|m| m.created_at).unwrap_or_default(),
            protected: meta.map(|m| m.protected).unwrap_or(false),
            description: meta.and_then(|m| m.description.clone()),
        });
    }
    list.sort_by_key(|a| a.created_at);
    Ok(list)
}

impl Repository {
    pub fn create_milestone(
        &self,
        commit_id: &str,
        name: &str,
        protected: bool,
        description: Option<&str>,
    ) -> io::Result<MilestoneRef> {
        create_milestone(&self.root, commit_id, name, protected, description)
    }

    pub fn create_milestone_with_tags(
        &self,
        commit_id: &str,
        name: &str,
        protected: bool,
        description: Option<&str>,
        tags: Vec<String>,
    ) -> io::Result<MilestoneRef> {
        create_milestone_with_tags(&self.root, commit_id, name, protected, description, tags)
    }

    // Stage 1: journal + lock + validate the milestone target.
    pub fn create_milestone_guarded(
        &self,
        commit_id: &str,
        name: &str,
        description: Option<&str>,
        protected: bool,
    ) -> io::Result<MilestoneRef> {
        self.create_milestone_guarded_with_tags(commit_id, name, description, protected, Vec::new())
    }

    pub fn create_milestone_guarded_with_tags(
        &self,
        commit_id: &str,
        name: &str,
        description: Option<&str>,
        protected: bool,
        tags: Vec<String>,
    ) -> io::Result<MilestoneRef> {
        use crate::operations::is_64_hex;
        use crate::transaction::{TransactionManager, TransactionType};

        let _lock = crate::transaction::RepoLock::acquire(&self.root, "milestones")?;
        TransactionManager::check_recovery_required(&self.root)?;

        if name.trim().is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Milestone name cannot be empty"));
        }
        if !is_64_hex(commit_id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Milestone target '{commit_id}' is not a 64-character hex commit id"),
            ));
        }
        self.read_commit(commit_id).map_err(|e| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Milestone target '{commit_id}' does not identify a readable commit: {e}"),
            )
        })?;

                let tx = TransactionManager::begin(
            self,
            TransactionType::CreateMilestone,
            serde_json::json!({ "name": name, "commit_id": commit_id }),
            None,
        )?;

        let tx_for_work = tx.clone();
        let result = (|| -> io::Result<MilestoneRef> {
            let before_evidence = crate::transaction::read_before_evidence(&self.root, &tx_for_work.tx_id)?
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
                    )
                })?;

            let ms = create_milestone_inner(
                &self.root,
                &tx_for_work.tx_id,
                Some(&before_evidence),
                commit_id,
                name,
                protected,
                description,
                tags,
            )?;
            TransactionManager::commit(self, tx_for_work, None, Some(commit_id.to_string()), None)?;
            Ok(ms)
        })();
        match result {
            Ok(ms) => Ok(ms),
            Err(e) => Err(crate::operations::compensation_error(self, tx, e)),
        }
    }

    // Stage 1: journal + lock for updates (deletion protection kept in the free function).
    pub fn update_milestone(
        &self,
        milestone_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        protected: Option<bool>,
        tags: Option<Vec<String>>,
    ) -> io::Result<MilestoneRef> {
                use crate::transaction::{TransactionManager, TransactionType};

        let _lock = crate::transaction::RepoLock::acquire(&self.root, "milestones")?;
        TransactionManager::check_recovery_required(&self.root)?;

                let tx = TransactionManager::begin(
            self,
            TransactionType::UpdateMilestone,
            serde_json::json!({ "milestone_id": milestone_id, "kind": "update" }),
            None,
        )?;

        let tx_for_work = tx.clone();
        let result = (|| -> io::Result<MilestoneRef> {
            let before_evidence = crate::transaction::read_before_evidence(&self.root, &tx_for_work.tx_id)?
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
                    )
                })?;

            let ms = update_milestone_inner(
                &self.root,
                &tx_for_work.tx_id,
                Some(&before_evidence),
                milestone_id,
                name,
                description,
                protected,
                tags,
            )?;
            TransactionManager::commit(self, tx_for_work, None, None, None)?;
            Ok(ms)
        })();
        match result {
            Ok(ms) => Ok(ms),
            Err(e) => Err(crate::operations::compensation_error(self, tx, e)),
        }
    }

    pub fn unprotect_milestone(&self, milestone_id: &str) -> io::Result<MilestoneRef> {
        self.update_milestone(milestone_id, None, None, Some(false), None)
    }

    // Stage 1: journal + lock; deletion protection kept (I16).
    pub fn delete_milestone(&self, milestone_id: &str) -> io::Result<()> {
                use crate::transaction::{TransactionManager, TransactionType};

        let _lock = crate::transaction::RepoLock::acquire(&self.root, "milestones")?;
        TransactionManager::check_recovery_required(&self.root)?;

                let tx = TransactionManager::begin(
            self,
            TransactionType::DeleteMilestone,
            serde_json::json!({ "milestone_id": milestone_id }),
            None,
        )?;

        let tx_for_work = tx.clone();
        let result = (|| -> io::Result<()> {
            let before_evidence = crate::transaction::read_before_evidence(&self.root, &tx_for_work.tx_id)?
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
                    )
                })?;

            delete_milestone_inner(&self.root, &tx_for_work.tx_id, Some(&before_evidence), milestone_id)?;
            TransactionManager::commit(self, tx_for_work, None, None, None)?;
            Ok(())
        })();
        match result {
            Ok(()) => Ok(()),
            Err(e) => Err(crate::operations::compensation_error(self, tx, e)),
        }
    }

    pub fn list_milestones(&self) -> io::Result<Vec<MilestoneRef>> {
        list_milestones(&self.root)
    }
}
