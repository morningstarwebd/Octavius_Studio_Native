//! Version control repository storage, authoritative refs manifest, and projections.

pub mod milestones;
pub mod objects;
pub mod reader;
pub mod reflog;
pub mod refs_manifest;
pub mod safety;
pub mod secure_path;

pub use reader::{ObjectReadError, MAX_COMPRESSED_OBJECT_BYTES, MAX_DECOMPRESSED_OBJECT_BYTES, MAX_RECURSION_DEPTH};
use crate::objects::{BranchRef, ReflogEntry};
pub use refs_manifest::{BranchMeta, HeadRef, MilestoneMeta, RefsManifest, SafetyRef, REFS_MANIFEST_FILE};
use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const VCS_DIR: &str = ".octavius-vcs";
pub const REPO_META_FILE: &str = "repository.json";
pub const HEAD_FILE: &str = "HEAD";
pub const DEFAULT_BRANCH_NAME: &str = "Main";
pub const DEFAULT_BRANCH_COLOR: &str = "#4ECDC4";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoMetadata {
    pub project_id: String,
    pub repo_schema_version: u32,
    pub created_at: i64,
    pub application_version: String,
}

#[derive(Debug, Clone)]
pub struct Repository {
    pub root: PathBuf,
    pub project_dir: PathBuf,
    pub meta: RepoMetadata,
}

impl AsRef<Path> for Repository {
    fn as_ref(&self) -> &Path {
        &self.root
    }
}

impl Repository {
    pub fn open_or_init(project_dir: &Path, project_id: &str) -> io::Result<Self> {
        let repo_root = project_dir.join(VCS_DIR);
        if repo_root.join(REPO_META_FILE).exists() {
            Self::open(project_dir)
        } else {
            Self::init(project_dir, project_id)
        }
    }

    pub fn init(project_dir: &Path, project_id: &str) -> io::Result<Self> {
        let root = project_dir.join(VCS_DIR);
        fs::create_dir_all(root.join("objects/snapshots"))?;
        fs::create_dir_all(root.join("objects/commits"))?;
        fs::create_dir_all(root.join("metadata/summaries"))?;
        fs::create_dir_all(root.join("refs/heads"))?;
        fs::create_dir_all(root.join("refs/milestones"))?;
        fs::create_dir_all(root.join("thumbnails"))?;
        fs::create_dir_all(root.join("transactions"))?;
        fs::create_dir_all(root.join("reflog/heads"))?;

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let meta = RepoMetadata {
            project_id: project_id.to_string(),
            repo_schema_version: 1,
            created_at: now_ms,
            application_version: octavius_format::generator_string(),
        };

        let meta_bytes = serde_json::to_vec_pretty(&meta)?;
        atomic_write(&root.join(REPO_META_FILE), &meta_bytes)?;

        let mut manifest = RefsManifest::new_initial(
            "main",
            DEFAULT_BRANCH_NAME,
            DEFAULT_BRANCH_COLOR,
            now_ms,
        );
        manifest.save(&root, None)?;

        Ok(Self {
            root,
            project_dir: project_dir.to_path_buf(),
            meta,
        })
    }

    pub fn open(project_dir: &Path) -> io::Result<Self> {
        let root = project_dir.join(VCS_DIR);
        if crate::migration::has_active_migration(&root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Repository has an incomplete migration. Recovery required via Repository::recover_interrupted_migration()",
            ));
        }
        let meta_path = root.join(REPO_META_FILE);
        let meta_bytes = fs::read(&meta_path)?;
        let meta: RepoMetadata = serde_json::from_slice(&meta_bytes)?;

        Ok(Self {
            root,
            project_dir: project_dir.to_path_buf(),
            meta,
        })
    }

    pub fn recover_interrupted_migration(
        project_dir: &Path,
    ) -> io::Result<crate::migration::MigrationRecoveryOutcome> {
        crate::migration::recover_interrupted_migration(project_dir)
    }

    pub fn get_head_target(&self) -> io::Result<String> {
        let manifest = RefsManifest::load(&self.root)?;
        match manifest.head.branch {
            Some(ref b) => Ok(format!("refs/heads/{b}")),
            None => Ok(manifest.head.detached_commit.unwrap_or_default()),
        }
    }

    pub fn get_head_branch(&self) -> io::Result<BranchRef> {
        let manifest = RefsManifest::load(&self.root)?;
        let branch_id = manifest
            .head
            .branch
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HEAD is detached"))?;
        self.get_branch(&branch_id)
    }

    pub fn set_head_branch(&self, branch_id: &str) -> io::Result<()> {
        let mut manifest = RefsManifest::load(&self.root)?;
        if !manifest.branches.contains_key(branch_id) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Branch {branch_id} does not exist in refs manifest"),
            ));
        }
        let old_gen = manifest.generation;
        manifest.generation += 1;
        manifest.head.branch = Some(branch_id.to_string());
        manifest.head.detached_commit = None;
        manifest.save(&self.root, Some(old_gen))
    }

    pub fn get_branch(&self, branch_id: &str) -> io::Result<BranchRef> {
        let manifest = RefsManifest::load(&self.root)?;
        let head_commit = manifest
            .branches
            .get(branch_id)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Branch not found"))?;
        let meta = manifest.branch_meta.get(branch_id).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "Branch metadata not found")
        })?;

        Ok(BranchRef {
            id: branch_id.to_string(),
            name: meta.name.clone(),
            color: meta.color.clone(),
            head_commit_id: head_commit,
            created_from_commit_id: None,
            created_at: meta.created_at,
            updated_at: meta.updated_at,
            archived: meta.archived,
        })
    }

    pub fn list_branches(&self) -> io::Result<Vec<BranchRef>> {
        let manifest = RefsManifest::load(&self.root)?;
        let mut list = Vec::new();
        for (b_id, meta) in &manifest.branch_meta {
            let head = manifest.branches.get(b_id).cloned().flatten();
            list.push(BranchRef {
                id: b_id.clone(),
                name: meta.name.clone(),
                color: meta.color.clone(),
                head_commit_id: head,
                created_from_commit_id: None,
                created_at: meta.created_at,
                updated_at: meta.updated_at,
                archived: meta.archived,
            });
        }
        list.sort_by_key(|a| a.created_at);
        Ok(list)
    }

    pub fn update_branch_head(
        &self,
        branch_id: &str,
        new_commit_id: &str,
        action: &str,
        message: Option<&str>,
    ) -> io::Result<()> {
        let mut manifest = RefsManifest::load(&self.root)?;
        let old_commit = manifest.branches.get(branch_id).cloned().flatten();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let old_gen = manifest.generation;
        manifest.generation += 1;
        manifest.branches.insert(branch_id.to_string(), Some(new_commit_id.to_string()));
        if let Some(m) = manifest.branch_meta.get_mut(branch_id) {
            m.updated_at = now_ms;
        }

        manifest.save(&self.root, Some(old_gen))?;

        self.append_reflog(
            branch_id,
            &ReflogEntry {
                timestamp: now_ms,
                old_commit_id: old_commit,
                new_commit_id: Some(new_commit_id.to_string()),
                action: action.to_string(),
                message: message.map(|s| s.to_string()),
            },
        )?;

        Ok(())
    }

    pub fn create_branch(
        &self,
        name: &str,
        from_commit_id: Option<&str>,
        color: Option<&str>,
    ) -> io::Result<BranchRef> {
        let mut manifest = RefsManifest::load(&self.root)?;
        let branch_id = uuid::Uuid::new_v4().to_string();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let old_gen = manifest.generation;
        manifest.generation += 1;
        manifest.branches.insert(branch_id.clone(), from_commit_id.map(|s| s.to_string()));
        manifest.branch_meta.insert(
            branch_id.clone(),
            BranchMeta {
                name: name.to_string(),
                color: color.unwrap_or(DEFAULT_BRANCH_COLOR).to_string(),
                created_at: now_ms,
                updated_at: now_ms,
                archived: false,
            },
        );

        manifest.save(&self.root, Some(old_gen))?;

        self.append_reflog(
            &branch_id,
            &ReflogEntry {
                timestamp: now_ms,
                old_commit_id: None,
                new_commit_id: from_commit_id.map(|s| s.to_string()),
                action: "branch_create".to_string(),
                message: Some(format!("Branch created from {:?}", from_commit_id)),
            },
        )?;

        self.get_branch(&branch_id)
    }

    pub fn write_thumbnail(&self, commit_id: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.root.join(format!("thumbnails/{commit_id}.jpg"));
        atomic_write(&path, bytes)
    }

    pub fn read_thumbnail(&self, commit_id: &str) -> Option<Vec<u8>> {
        let path = self.root.join(format!("thumbnails/{commit_id}.jpg"));
        fs::read(path).ok()
    }
}
