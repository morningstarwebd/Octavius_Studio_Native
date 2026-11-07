//! Safety reference management conforming to §10.1, §10.6.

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

    let mut manifest = RefsManifest::load(repo_root)?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    let sref = SafetyRef {
        commit: commit_id.to_string(),
        reason: reason.to_string(),
        created_at: now_ms,
        expires_at,
    };

    let old_gen = manifest.generation;
    manifest.generation += 1;
    manifest.safety.insert(name.to_string(), sref.clone());
    manifest.save(repo_root, Some(old_gen))?;

    let _ = crate::repository::reflog::append_safety_reflog(
        repo_root,
        name,
        &ReflogEntry {
            timestamp: now_ms,
            old_commit_id: None,
            new_commit_id: Some(commit_id.to_string()),
            action: "safety_create".to_string(),
            message: Some(reason.to_string()),
        },
    );

    Ok(sref)
}

pub fn move_safety_ref(
    repo_root: &Path,
    name: &str,
    new_commit_id: &str,
    reason: &str,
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

    let mut manifest = RefsManifest::load(repo_root)?;
    let old_commit = {
        let existing = manifest.safety.get_mut(name).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Safety reference '{name}' not found"),
            )
        })?;
        let old = existing.commit.clone();
        existing.commit = new_commit_id.to_string();
        existing.reason = reason.to_string();
        old
    };

    let updated = manifest.safety.get(name).unwrap().clone();
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    let old_gen = manifest.generation;
    manifest.generation += 1;
    manifest.save(repo_root, Some(old_gen))?;

    let _ = crate::repository::reflog::append_safety_reflog(
        repo_root,
        name,
        &ReflogEntry {
            timestamp: now_ms,
            old_commit_id: Some(old_commit),
            new_commit_id: Some(new_commit_id.to_string()),
            action: "safety_move".to_string(),
            message: Some(reason.to_string()),
        },
    );

    Ok(updated)
}

pub fn delete_safety_ref(repo_root: &Path, name: &str) -> io::Result<()> {
    let mut manifest = RefsManifest::load(repo_root)?;
    if let Some(removed) = manifest.safety.remove(name) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let old_gen = manifest.generation;
        manifest.generation += 1;
        manifest.save(repo_root, Some(old_gen))?;

        let _ = crate::repository::reflog::append_safety_reflog(
            repo_root,
            name,
            &ReflogEntry {
                timestamp: now_ms,
                old_commit_id: Some(removed.commit),
                new_commit_id: None,
                action: "safety_delete".to_string(),
                message: Some(format!("Deleted safety ref '{name}'")),
            },
        );
    }
    Ok(())
}

pub fn list_safety_refs(repo_root: &Path) -> io::Result<Vec<(String, SafetyRef)>> {
    let manifest = RefsManifest::load(repo_root)?;
    let mut list: Vec<(String, SafetyRef)> = manifest.safety.into_iter().collect();
    list.sort_by_key(|(_, r)| r.created_at);
    Ok(list)
}

impl Repository {
    pub fn create_safety_ref(
        &self,
        name: &str,
        commit_id: &str,
        reason: &str,
        expires_at: Option<i64>,
    ) -> io::Result<SafetyRef> {
        create_safety_ref(&self.root, name, commit_id, reason, expires_at)
    }

    pub fn move_safety_ref(
        &self,
        name: &str,
        new_commit_id: &str,
        reason: &str,
    ) -> io::Result<SafetyRef> {
        move_safety_ref(&self.root, name, new_commit_id, reason)
    }

    pub fn delete_safety_ref(&self, name: &str) -> io::Result<()> {
        delete_safety_ref(&self.root, name)
    }

    pub fn list_safety_refs(&self) -> io::Result<Vec<(String, SafetyRef)>> {
        list_safety_refs(&self.root)
    }
}
