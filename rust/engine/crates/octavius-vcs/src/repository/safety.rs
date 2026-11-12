//! Safety reference management conforming to Â§10.1, Â§10.6.

use super::refs_manifest::{RefsManifest, SafetyRef};
use super::Repository;
use crate::objects::ReflogEntry;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn create_safety_ref(
    repo_root: &Path,
    name: &str,
    commit_id: &str,
    reason: &str,
    expires_at: Option<i64>,
    tx_id: Option<&str>,
    evidence: Option<&crate::transaction::RefsBeforeEvidence>,
) -> io::Result<SafetyRef> {
    if commit_id.len() != 64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Invalid commit ID '{commit_id}': expected 64 hex characters"),
        ));
    }
    let commit_path = repo_root
        .join("objects/commits")
        .join(&commit_id[..2])
        .join(format!("{}.json", &commit_id[2..]));
    if !commit_path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Cannot create safety ref '{name}': target commit '{commit_id}' does not exist"),
        ));
    }

    let manifest = RefsManifest::load(repo_root)?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    let sref = SafetyRef::manual(commit_id.to_string(), reason.to_string(), now_ms, expires_at);

    let transitions = vec![crate::transaction::RefsTransition {
        transition_id: crate::transaction::refs_transition_id(),
        transition_index: 0,
        op: "safety_pin_create".to_string(),
        r#ref: serde_json::json!({ "kind": "safety_pin", "pin_id": name }),
        before: serde_json::json!({ "absent": true }),
        after: serde_json::json!({
            "pin_id": name,
            "commit_id": commit_id,
            "reason": reason,
            "created_at": now_ms,
            "expires_at": expires_at,
        }),
    }];
    let sref_clone = sref.clone();
    crate::transaction::refs_publication::publish_refs_transitions_path(
        repo_root,
        tx_id.unwrap_or("untracked_safety_create"),
        manifest,
        transitions,
        evidence,
        |m| {
            m.safety.insert(name.to_string(), sref_clone);
        },
    )?;

    crate::repository::reflog::append_safety_reflog(
        repo_root,
        name,
        &ReflogEntry {
            timestamp: now_ms,
            old_commit_id: None,
            new_commit_id: Some(commit_id.to_string()),
            action: "safety_create".to_string(),
            message: Some(reason.to_string()),
        },
    )?;

    Ok(sref)
}

pub fn move_safety_ref(
    repo_root: &Path,
    name: &str,
    new_commit_id: &str,
    reason: &str,
    tx_id: Option<&str>,
    evidence: Option<&crate::transaction::RefsBeforeEvidence>,
) -> io::Result<SafetyRef> {
    if new_commit_id.len() != 64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Invalid commit ID '{new_commit_id}': expected 64 hex characters"),
        ));
    }
    let commit_path = repo_root
        .join("objects/commits")
        .join(&new_commit_id[..2])
        .join(format!("{}.json", &new_commit_id[2..]));
    if !commit_path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Cannot move safety ref '{name}': target commit '{new_commit_id}' does not exist"),
        ));
    }

    let manifest = RefsManifest::load(repo_root)?;
    let old_commit = manifest
        .safety
        .get(name)
        .map(|s| s.commit.clone())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Safety reference '{name}' not found"),
            )
        })?;
    let before_pin = manifest.safety.get(name).cloned();
    let updated = {
        let mut e = before_pin.clone().expect("checked above");
        e.commit = new_commit_id.to_string();
        e.reason = reason.to_string();
        e
    };
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    let transitions = vec![crate::transaction::RefsTransition {
        transition_id: crate::transaction::refs_transition_id(),
        transition_index: 0,
        op: "safety_pin_move".to_string(),
        r#ref: serde_json::json!({ "kind": "safety_pin", "pin_id": name }),
        before: serde_json::json!({ "pin_id": name, "commit_id": old_commit }),
        after: serde_json::json!({
            "pin_id": name,
            "commit_id": new_commit_id,
            "reason": reason,
            "created_at": now_ms,
        }),
    }];
    let updated_clone = updated.clone();
    crate::transaction::refs_publication::publish_refs_transitions_path(
        repo_root,
        tx_id.unwrap_or("untracked_safety_move"),
        manifest,
        transitions,
        evidence,
        |m| {
            m.safety.insert(name.to_string(), updated_clone);
        },
    )?;

    crate::repository::reflog::append_safety_reflog(
        repo_root,
        name,
        &ReflogEntry {
            timestamp: now_ms,
            old_commit_id: Some(old_commit),
            new_commit_id: Some(new_commit_id.to_string()),
            action: "safety_move".to_string(),
            message: Some(reason.to_string()),
        },
    )?;

    Ok(updated)
}

pub fn delete_safety_ref(
    repo_root: &Path,
    name: &str,
    tx_id: Option<&str>,
    evidence: Option<&crate::transaction::RefsBeforeEvidence>,
) -> io::Result<()> {
    let manifest = RefsManifest::load(repo_root)?;
    if let Some(removed) = manifest.safety.get(name).cloned() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let transitions = vec![crate::transaction::RefsTransition {
            transition_id: crate::transaction::refs_transition_id(),
            transition_index: 0,
            op: "safety_pin_delete".to_string(),
            r#ref: serde_json::json!({ "kind": "safety_pin", "pin_id": name }),
            before: serde_json::json!({
                "pin_id": name,
                "commit_id": removed.commit,
                "reason": removed.reason,
                "created_at": removed.created_at,
            }),
            after: serde_json::json!({ "absent": true }),
        }];
        crate::transaction::refs_publication::publish_refs_transitions_path(
            repo_root,
            tx_id.unwrap_or("untracked_safety_delete"),
            manifest,
            transitions,
            evidence,
            |m| {
                m.safety.remove(name);
            },
        )?;

        crate::repository::reflog::append_safety_reflog(
            repo_root,
            name,
            &ReflogEntry {
                timestamp: now_ms,
                old_commit_id: Some(removed.commit),
                new_commit_id: None,
                action: "safety_delete".to_string(),
                message: Some(format!("Deleted safety ref '{name}'")),
            },
        )?;
    }
    Ok(())
}

pub fn list_safety_refs(repo_root: &Path) -> io::Result<Vec<(String, SafetyRef)>> {
    let manifest = RefsManifest::load(repo_root)?;
    let mut list: Vec<(String, SafetyRef)> = manifest.safety.into_iter().collect();
    list.sort_by_key(|(_, r)| r.created_at);
    Ok(list)
}

// Safety-reference lifecycle contract (explicit, documented):
// `expires_at` is stored for diagnostics and intentionally NOT enforced by this layer.
// Safety references are indefinite GC roots (rollback pins are meant to outlive any
// expiry). Expiry enforcement is a GC-stage decision and GC is out of scope for Stage 1.
// All ref mutations pass through lock + journal + existence validation.
impl Repository {
    // Stage 1: journal + lock for safety-reference mutations.
    pub fn create_safety_ref(
        &self,
        name: &str,
        commit_id: &str,
        reason: &str,
        expires_at: Option<i64>,
    ) -> io::Result<SafetyRef> {
                use crate::transaction::{TransactionManager, TransactionType};

        let _lock = crate::transaction::RepoLock::acquire(&self.root, "safety_refs")?;
        TransactionManager::check_recovery_required(&self.root)?;

                let tx = TransactionManager::begin(
            self,
            TransactionType::CreateMilestone,
            serde_json::json!({ "safety_ref": name, "kind": "create" }),
            None,
        )?;

        let tx_for_work = tx.clone();
        let result = (|| -> io::Result<SafetyRef> {
            let evidence = crate::transaction::read_before_evidence(
                &self.root,
                &tx_for_work.tx_id,
            )?
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
                )
            })?;
            let r = create_safety_ref(&self.root, name, commit_id, reason, expires_at, Some(&tx_for_work.tx_id), Some(&evidence))?;
            TransactionManager::commit(self, tx_for_work, None, Some(commit_id.to_string()), None)?;
            Ok(r)
        })();
        match result {
            Ok(r) => Ok(r),
            Err(e) => Err(crate::operations::compensation_error(self, tx, e)),
        }
    }

    pub fn move_safety_ref(
        &self,
        name: &str,
        new_commit_id: &str,
        reason: &str,
    ) -> io::Result<SafetyRef> {
                use crate::transaction::{TransactionManager, TransactionType};

        let _lock = crate::transaction::RepoLock::acquire(&self.root, "safety_refs")?;
        TransactionManager::check_recovery_required(&self.root)?;

                let tx = TransactionManager::begin(
            self,
            TransactionType::CreateMilestone,
            serde_json::json!({ "safety_ref": name, "kind": "move" }),
            None,
        )?;

        let tx_for_work = tx.clone();
        let result = (|| -> io::Result<SafetyRef> {
            let evidence = crate::transaction::read_before_evidence(
                &self.root,
                &tx_for_work.tx_id,
            )?
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
                )
            })?;
            let r = move_safety_ref(&self.root, name, new_commit_id, reason, Some(&tx_for_work.tx_id), Some(&evidence))?;
            TransactionManager::commit(self, tx_for_work, None, Some(new_commit_id.to_string()), None)?;
            Ok(r)
        })();
        match result {
            Ok(r) => Ok(r),
            Err(e) => Err(crate::operations::compensation_error(self, tx, e)),
        }
    }

    pub fn delete_safety_ref(&self, name: &str) -> io::Result<()> {
                use crate::transaction::{TransactionManager, TransactionType};

        let _lock = crate::transaction::RepoLock::acquire(&self.root, "safety_refs")?;
        TransactionManager::check_recovery_required(&self.root)?;

                let tx = TransactionManager::begin(
            self,
            TransactionType::DeleteMilestone,
            serde_json::json!({ "safety_ref": name, "kind": "delete" }),
            None,
        )?;

        let tx_for_work = tx.clone();
        let result = (|| -> io::Result<()> {
            let evidence = crate::transaction::read_before_evidence(
                &self.root,
                &tx_for_work.tx_id,
            )?
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
                )
            })?;
            delete_safety_ref(&self.root, name, Some(&tx_for_work.tx_id), Some(&evidence))?;
            TransactionManager::commit(self, tx_for_work, None, None, None)?;
            Ok(())
        })();
        match result {
            Ok(()) => Ok(()),
            Err(e) => Err(crate::operations::compensation_error(self, tx, e)),
        }
    }

    pub fn list_safety_refs(&self) -> io::Result<Vec<(String, SafetyRef)>> {
        list_safety_refs(&self.root)
    }
}
