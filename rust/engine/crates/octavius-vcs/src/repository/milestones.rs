//! Milestone reference management conforming to §10.1, §10.6, and Invariant I16.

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

pub fn create_milestone_with_tags(
    repo_root: &Path,
    commit_id: &str,
    name: &str,
    protected: bool,
    description: Option<&str>,
    tags: Vec<String>,
) -> io::Result<MilestoneRef> {
    let mut manifest = RefsManifest::load(repo_root)?;
    let id = uuid::Uuid::new_v4().to_string();
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    let old_gen = manifest.generation;
    manifest.generation += 1;
    manifest.milestones.insert(id.clone(), commit_id.to_string());
    manifest.milestone_meta.insert(
        id.clone(),
        MilestoneMeta {
            name: name.to_string(),
            description: description.map(|s| s.to_string()),
            created_at: now_ms,
            protected,
            tags,
        },
    );
    manifest.save(repo_root, Some(old_gen))?;

    Ok(MilestoneRef {
        id,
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
    let mut manifest = RefsManifest::load(repo_root)?;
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
        .get_mut(milestone_id)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Milestone metadata for '{milestone_id}' not found"),
            )
        })?;

    if let Some(n) = name {
        meta.name = n.to_string();
    }
    if let Some(d) = description {
        meta.description = Some(d.to_string());
    }
    if let Some(p) = protected {
        meta.protected = p;
    }
    if let Some(t) = tags {
        meta.tags = t;
    }

    let updated_meta = meta.clone();
    let old_gen = manifest.generation;
    manifest.generation += 1;
    manifest.save(repo_root, Some(old_gen))?;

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
    let mut manifest = RefsManifest::load(repo_root)?;
    if let Some(meta) = manifest.milestone_meta.get(milestone_id) {
        if meta.protected {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Invariant I16: Cannot delete protected milestone '{milestone_id}' ({})", meta.name),
            ));
        }
    }
    if manifest.milestones.remove(milestone_id).is_some() {
        manifest.milestone_meta.remove(milestone_id);
        let old_gen = manifest.generation;
        manifest.generation += 1;
        manifest.save(repo_root, Some(old_gen))?;
    }
    Ok(())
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

    pub fn update_milestone(
        &self,
        milestone_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        protected: Option<bool>,
        tags: Option<Vec<String>>,
    ) -> io::Result<MilestoneRef> {
        update_milestone(&self.root, milestone_id, name, description, protected, tags)
    }

    pub fn unprotect_milestone(&self, milestone_id: &str) -> io::Result<MilestoneRef> {
        unprotect_milestone(&self.root, milestone_id)
    }

    pub fn delete_milestone(&self, milestone_id: &str) -> io::Result<()> {
        delete_milestone(&self.root, milestone_id)
    }

    pub fn list_milestones(&self) -> io::Result<Vec<MilestoneRef>> {
        list_milestones(&self.root)
    }
}
