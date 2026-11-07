//! Authoritative `refs.json` manifest conforming to §10.1, §10.6, and Invariant I17.

use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

pub const REFS_MANIFEST_FILE: &str = "refs.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HeadRef {
    pub branch: Option<String>,
    pub detached_commit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BranchMeta {
    pub name: String,
    pub color: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MilestoneMeta {
    pub name: String,
    pub description: Option<String>,
    pub created_at: i64,
    #[serde(default)]
    pub protected: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SafetyRef {
    pub commit: String,
    pub reason: String,
    pub created_at: i64,
    pub expires_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RefsManifest {
    pub format: String,
    pub schema_version: u32,
    pub generation: u64,
    pub head: HeadRef,
    pub branches: HashMap<String, Option<String>>,
    pub branch_meta: HashMap<String, BranchMeta>,
    pub milestones: HashMap<String, String>,
    pub milestone_meta: HashMap<String, MilestoneMeta>,
    pub safety: HashMap<String, SafetyRef>,
    pub updated_by_txn: Option<String>,
}

impl RefsManifest {
    pub fn new_initial(
        branch_id: &str,
        branch_name: &str,
        color: &str,
        now_ms: i64,
    ) -> Self {
        let mut branches = HashMap::new();
        branches.insert(branch_id.to_string(), None);

        let mut branch_meta = HashMap::new();
        branch_meta.insert(
            branch_id.to_string(),
            BranchMeta {
                name: branch_name.to_string(),
                color: color.to_string(),
                created_at: now_ms,
                updated_at: now_ms,
                archived: false,
            },
        );

        Self {
            format: "octavius.refs".to_string(),
            schema_version: 1,
            generation: 1,
            head: HeadRef {
                branch: Some(branch_id.to_string()),
                detached_commit: None,
            },
            branches,
            branch_meta,
            milestones: HashMap::new(),
            milestone_meta: HashMap::new(),
            safety: HashMap::new(),
            updated_by_txn: None,
        }
    }

    pub fn load(repo_root: &Path) -> io::Result<Self> {
        let manifest_path = repo_root.join(REFS_MANIFEST_FILE);
        if !manifest_path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Authoritative refs manifest not found at {:?}", manifest_path),
            ));
        }
        const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
        let bytes = crate::repository::secure_path::read_bounded_bytes(
            repo_root,
            &manifest_path,
            MAX_MANIFEST_BYTES,
        )?;
        let manifest: Self = serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("RefsManifestCorrupt: {}", e),
            )
        })?;
        manifest.validate_head_ref()?;
        Ok(manifest)
    }

    pub fn validate_head_ref(&self) -> io::Result<()> {
        match (&self.head.branch, &self.head.detached_commit) {
            (Some(b), None) => {
                if !self.branches.contains_key(b) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Invariant I15 violation: HEAD points to missing branch '{b}'"),
                    ));
                }
            }
            (None, Some(_)) => {}
            (Some(_), Some(_)) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invariant I15 violation: HEAD cannot specify both branch and detached commit",
                ));
            }
            (None, None) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invariant I15 violation: HEAD must point to either a branch or a detached commit",
                ));
            }
        }
        Ok(())
    }

    pub fn save(
        &mut self,
        repo_root: &Path,
        expected_generation: Option<u64>,
    ) -> io::Result<()> {
        self.validate_head_ref()?;
        if let Some(exp) = expected_generation {
            if self.generation <= exp {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "NonMonotonicGeneration: new generation {} must be > expected {}",
                        self.generation, exp
                    ),
                ));
            }
        }
        let bytes = serde_json::to_vec_pretty(&self)?;
        atomic_write(&repo_root.join(REFS_MANIFEST_FILE), &bytes)?;
        self.sync_projections(repo_root)?;
        Ok(())
    }

    pub fn sync_projections(&self, repo_root: &Path) -> io::Result<()> {
        // Sync HEAD projection
        let head_str = match (&self.head.branch, &self.head.detached_commit) {
            (Some(b), _) => format!("ref: refs/heads/{b}\n"),
            (None, Some(c)) => format!("{c}\n"),
            (None, None) => String::new(),
        };
        atomic_write(&repo_root.join("HEAD"), head_str.as_bytes())?;

        // Sync refs/heads projections
        let heads_dir = repo_root.join("refs/heads");
        fs::create_dir_all(&heads_dir)?;
        for (b_id, commit_opt) in &self.branches {
            let ref_path = heads_dir.join(b_id);
            if let Some(c) = commit_opt {
                atomic_write(&ref_path, c.as_bytes())?;
            } else if ref_path.exists() {
                let _ = fs::remove_file(&ref_path);
            }

            if let Some(meta) = self.branch_meta.get(b_id) {
                let b_ref = crate::objects::BranchRef {
                    id: b_id.clone(),
                    name: meta.name.clone(),
                    color: meta.color.clone(),
                    head_commit_id: commit_opt.clone(),
                    created_from_commit_id: None,
                    created_at: meta.created_at,
                    updated_at: meta.updated_at,
                    archived: meta.archived,
                };
                let meta_bytes = serde_json::to_vec_pretty(&b_ref)?;
                atomic_write(&heads_dir.join(format!("{b_id}.meta.json")), &meta_bytes)?;
            }
        }

        // Sync refs/milestones projections (§10.1, §10.6)
        let milestones_dir = repo_root.join("refs/milestones");
        fs::create_dir_all(&milestones_dir)?;
        for (m_id, commit_id) in &self.milestones {
            let ref_path = milestones_dir.join(m_id);
            atomic_write(&ref_path, commit_id.as_bytes())?;
            if let Some(meta) = self.milestone_meta.get(m_id) {
                let meta_bytes = serde_json::to_vec_pretty(meta)?;
                atomic_write(&milestones_dir.join(format!("{m_id}.meta.json")), &meta_bytes)?;
            }
        }
        if let Ok(entries) = fs::read_dir(&milestones_dir) {
            for entry in entries.flatten() {
                let file_name = entry.file_name().to_string_lossy().to_string();
                let base_id = file_name.strip_suffix(".meta.json").unwrap_or(&file_name);
                if !self.milestones.contains_key(base_id) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }

        // Sync refs/safety projections (§10.1, §10.6)
        let safety_dir = repo_root.join("refs/safety");
        fs::create_dir_all(&safety_dir)?;
        for (s_id, s_ref) in &self.safety {
            let ref_path = safety_dir.join(s_id);
            atomic_write(&ref_path, s_ref.commit.as_bytes())?;
            let meta_bytes = serde_json::to_vec_pretty(s_ref)?;
            atomic_write(&safety_dir.join(format!("{s_id}.meta.json")), &meta_bytes)?;
        }
        if let Ok(entries) = fs::read_dir(&safety_dir) {
            for entry in entries.flatten() {
                let file_name = entry.file_name().to_string_lossy().to_string();
                let base_id = file_name.strip_suffix(".meta.json").unwrap_or(&file_name);
                if !self.safety.contains_key(base_id) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }

        Ok(())
    }
}
