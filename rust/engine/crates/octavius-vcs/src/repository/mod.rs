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
use crate::transaction::{TransactionManager, TransactionType};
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

/// Commit ids that may address content-addressed files: exactly 64 lowercase
/// hex characters. Rejecting anything else before it becomes a path component
/// keeps public file APIs (thumbnails and friends) inside the repository.
fn validate_commit_id_component(commit_id: &str) -> io::Result<()> {
    if commit_id.len() == 64
        && commit_id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Invalid commit id {commit_id:?}: expected 64 lowercase hex characters"),
        ))
    }
}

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
    /// Non-following regular-file check. Never resolves a symlink, never stats its
    /// target and never traverses anything — `symlink_metadata` inspects the entry
    /// itself. A real regular `repository.json`/`refs.json` is the ONLY acceptable
    /// input to the open path; every other entry type — symlink (valid, dangling,
    /// or otherwise), directory, socket, fifo — is treated as prior-use evidence
    /// (N1-1) or a missing manifest (N1-2).
    fn regular_file_non_following(path: &Path) -> bool {
        match fs::symlink_metadata(path) {
            Ok(m) => m.file_type().is_file(),
            Err(_) => false,
        }
    }

    pub fn open_or_init(project_dir: &Path, project_id: &str) -> io::Result<Self> {
        let repo_root = project_dir.join(VCS_DIR);
        let meta_path = repo_root.join(REPO_META_FILE);
        if Self::regular_file_non_following(&meta_path) {
            // N1-2: valid metadata with missing refs manifest — fail closed.
            Self::require_refs_manifest(&repo_root)?;
            Self::open(project_dir)
        } else {
            // N1-1: metadata missing — refuse to initialize over an existing store.
            if let Some(evidence) = Self::prior_use_evidence(&repo_root) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "DataLossPrecondition: repository metadata at '{}' is missing, but evidence of prior \
                         repository use exists ({evidence}). Refusing to initialize; no files, directories or \
                         projections were modified, created, moved or deleted. Restore '{}' from a backup, \
                         or handle the repository manually after inspection.",
                        meta_path.display(),
                        REPO_META_FILE
                    ),
                ));
            }
            Self::init(project_dir, project_id)
        }
    }

    /// Scans the repository store for evidence of prior use. Returns the first few
    /// relative paths that prove the store is not fresh, or `None` if the store is
    /// absent or contains only (empty) directories — genuinely fresh scaffold.
    ///
    /// The scan performs no writes whatsoever. It never follows directory symlinks
    /// and never crosses `repo_root`; symlinks — including dangling links — are
    /// reported as evidence rather than traversed. Unreadable directories are also
    /// treated as evidence (fail-closed).
    fn prior_use_evidence(repo_root: &Path) -> Option<String> {
        if !repo_root.exists() {
            return None;
        }
        let mut stack: Vec<(PathBuf, usize)> = vec![(repo_root.to_path_buf(), 0)];
        let mut found: Vec<String> = Vec::new();
        let mut inspected: usize = 0;
        const MAX_ENTRIES: usize = 100_000;
        const MAX_DEPTH: usize = 64;
        while let Some((dir, depth)) = stack.pop() {
            if depth > MAX_DEPTH {
                return Some(format!("unexpectedly deep path '{}' (scan aborted)", dir.display()));
            }
            let rd = match fs::read_dir(&dir) {
                Ok(rd) => rd,
                Err(e) => {
                    return Some(format!("unreadable directory '{}' (read error: {e})", dir.display()));
                }
            };
            for entry in rd.flatten() {
                inspected += 1;
                if inspected > MAX_ENTRIES {
                    return Some(format!("store exceeds scan budget ({MAX_ENTRIES} entries) — refusing init"));
                }
                let path = entry.path();
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if is_dir {
                    // NOTE: file_type() does NOT follow symlinks, so a symlink to a
                    // directory reports is_dir() == false and is recorded as evidence
                    // below — its target is never traversed.
                    stack.push((path, depth + 1));
                    continue;
                }
                let rel = path
                    .strip_prefix(repo_root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                found.push(rel);
                if found.len() >= 3 {
                    return Some(found.join(", "));
                }
            }
        }
        if found.is_empty() {
            None
        } else {
            Some(found.join(", "))
        }
    }

    /// Refuses to open the repository when the refs manifest is missing, even if
    /// the repository metadata is present and readable. The engine must never
    /// expose an open handle that cannot see its authoritative references.
    fn require_refs_manifest(repo_root: &Path) -> io::Result<()> {
        let refs = repo_root.join(REFS_MANIFEST_FILE);
        if Self::regular_file_non_following(&refs) {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "MissingRefsManifest: repository metadata exists but the refs manifest at '{}' is missing. \
                 Refusing to open; no files, directories, projections, branches or milestones were \
                 created, rewritten or deleted. Restore '{}' from a backup, or handle the repository \
                 manually after inspection.",
                refs.display(),
                REFS_MANIFEST_FILE
            ),
        ))
    }

    /// Programmer-facing initialization primitive.
    ///
    /// Precondition: the target `.octavius-vcs` store is absent or contains no
    /// files (a fresh, genuinely empty scaffold). This function performs no
    /// store-emptiness check of its own — it will happily overwrite an existing,
    /// evidence-bearing store. Production code must never call it directly; all
    /// production paths flow through `open_or_init`, which applies the store-aware
    /// guard and fails closed. Tests and tooling that intentionally build fresh
    /// repositories may call it directly.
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
        // N1-2 belt-and-braces: even direct `Repository::open` callers refuse a
        // metadata-without-refs-manifest repository. The engine relies on the
        // manifest as the sole authority for references; exposing a repo without
        // it is unacceptable.
        Self::require_refs_manifest(&root)?;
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
        let manifest = RefsManifest::load(&self.root)?;
        if !manifest.branches.contains_key(branch_id) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Branch {branch_id} does not exist in refs manifest"),
            ));
        }
        let head = manifest.head.branch.clone();
        let transitions = vec![crate::transaction::RefsTransition {
            transition_id: crate::transaction::refs_transition_id(),
            transition_index: 0,
            op: "head_branch".to_string(),
            r#ref: serde_json::json!({ "kind": "head_branch" }),
            before: serde_json::json!({ "branch": head }),
            after: serde_json::json!({ "branch": branch_id }),
        }];
        crate::transaction::refs_publication::publish_refs_transitions(
            self,
            "untracked_set_head_branch",
            manifest,
            transitions,
            None,
            |m| {
                m.head.branch = Some(branch_id.to_string());
                m.head.detached_commit = None;
            },
        )?;
        Ok(())
    }

    pub(crate) fn publish_head_branch(
        &self,
        branch_id: &str,
        tx_id: &str,
        evidence: &crate::transaction::RefsBeforeEvidence,
    ) -> io::Result<()> {
        let manifest = RefsManifest::load(&self.root)?;
        if !manifest.branches.contains_key(branch_id) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Branch {branch_id} does not exist in refs manifest"),
            ));
        }
        let head = manifest.head.branch.clone();
        let transitions = vec![crate::transaction::RefsTransition {
            transition_id: crate::transaction::refs_transition_id(),
            transition_index: 0,
            op: "head_branch".to_string(),
            r#ref: serde_json::json!({ "kind": "head_branch" }),
            before: serde_json::json!({ "branch": head }),
            after: serde_json::json!({ "branch": branch_id }),
        }];
        crate::transaction::refs_publication::publish_refs_transitions(
            self,
            tx_id,
            manifest,
            transitions,
            Some(evidence),
            |m| {
                m.head.branch = Some(branch_id.to_string());
                m.head.detached_commit = None;
            },
        )?;
        Ok(())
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
        let manifest = RefsManifest::load(&self.root)?;
        let old_commit = manifest.branches.get(branch_id).cloned().flatten();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let transitions = vec![crate::transaction::RefsTransition {
            transition_id: crate::transaction::refs_transition_id(),
            transition_index: 0,
            op: "branch_head".to_string(),
            r#ref: serde_json::json!({ "kind": "branch_head", "branch_id": branch_id }),
            before: serde_json::json!({ "head_commit_id": old_commit }),
            after: serde_json::json!({ "head_commit_id": new_commit_id }),
        }];
        crate::transaction::refs_publication::publish_refs_transitions(
            self,
            "untracked_update_branch_head",
            manifest,
            transitions,
            None,
            |m| {
                m.branches
                    .insert(branch_id.to_string(), Some(new_commit_id.to_string()));
                if let Some(meta) = m.branch_meta.get_mut(branch_id) {
                    meta.updated_at = now_ms;
                }
            },
        )?;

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

    /// Transaction-backed publication of a branch head (save/combine/delta paths).
    /// Requires the full before-image evidence; refuses publication otherwise.
    pub(crate) fn publish_branch_head(
        &self,
        branch_id: &str,
        new_commit_id: &str,
        action: &str,
        message: Option<&str>,
        tx_id: &str,
        evidence: &crate::transaction::RefsBeforeEvidence,
    ) -> io::Result<()> {
        let manifest = RefsManifest::load(&self.root)?;
        let old_commit = manifest.branches.get(branch_id).cloned().flatten();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let transitions = vec![crate::transaction::RefsTransition {
            transition_id: crate::transaction::refs_transition_id(),
            transition_index: 0,
            op: "branch_head".to_string(),
            r#ref: serde_json::json!({ "kind": "branch_head", "branch_id": branch_id }),
            before: serde_json::json!({ "head_commit_id": old_commit }),
            after: serde_json::json!({ "head_commit_id": new_commit_id }),
        }];
        crate::transaction::refs_publication::publish_refs_transitions(
            self,
            tx_id,
            manifest,
            transitions,
            Some(evidence),
            |m| {
                m.branches
                    .insert(branch_id.to_string(), Some(new_commit_id.to_string()));
                if let Some(meta) = m.branch_meta.get_mut(branch_id) {
                    meta.updated_at = now_ms;
                }
            },
        )?;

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
        // NOTE: caller holds the repository lock; this function intentionally
        // does NOT re-acquire it (the OS file handle is exclusive per process).
        crate::transaction::TransactionManager::check_recovery_required(&self.root)?;

        let branch_id = uuid::Uuid::new_v4().to_string();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let head_commit_id = match from_commit_id {
            Some(id) => {
                // Validate BEFORE any state is mutated (CB-2: refuse unknown commit ids).
                self.read_commit(id).map_err(|e| {
                    io::Error::new(io::ErrorKind::NotFound, format!("Branch creation from '{id}' is not a readable commit: {e}"))
                })?;
                Some(id.to_string())
            }
            None => None,
        };

        let tx = TransactionManager::begin(
            self,
            TransactionType::CreateBranch,
            serde_json::json!({
                "branch_name": name,
                "from_commit_id": head_commit_id,
            }),
            None,
        )?;

        let tx_for_work = tx.clone();
        let commit_head_for_work = head_commit_id.clone();
        let result = (|| -> io::Result<BranchRef> {
            let before_evidence = crate::transaction::read_before_evidence(
                &self.root,
                &tx_for_work.tx_id,
            )?
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Transaction intent carries no before-image publication evidence; refusing to publish refs.",
                )
            })?;

            let transitions = vec![crate::transaction::RefsTransition {
                transition_id: crate::transaction::refs_transition_id(),
                transition_index: 0,
                op: "branch_create".to_string(),
                r#ref: serde_json::json!({ "kind": "branch_create", "branch_id": branch_id }),
                before: serde_json::json!({ "absent": true }),
                after: serde_json::json!({
                    "branch_id": branch_id,
                    "name": name,
                    "head_commit_id": head_commit_id,
                    "created_at": now_ms,
                }),
            }];
            crate::transaction::refs_publication::publish_refs_transitions(
                self,
                &tx_for_work.tx_id,
                RefsManifest::load(&self.root)?,
                transitions,
                Some(&before_evidence),
                |m| {
                    m.branches
                        .insert(branch_id.clone(), head_commit_id.clone());
                    m.branch_meta.insert(
                        branch_id.clone(),
                        BranchMeta {
                            name: name.to_string(),
                            color: color.unwrap_or(DEFAULT_BRANCH_COLOR).to_string(),
                            created_at: now_ms,
                            updated_at: now_ms,
                            archived: false,
                        },
                    );
                },
            )?;

            self.append_reflog(
                &branch_id,
                &ReflogEntry {
                    timestamp: now_ms,
                    old_commit_id: None,
                    new_commit_id: head_commit_id.clone(),
                    action: "branch_create".to_string(),
                    message: Some(format!("Branch created from {:?}", head_commit_id)),
                },
            )?;

            let branch = BranchRef {
                id: branch_id.clone(),
                name: name.to_string(),
                color: color.unwrap_or(DEFAULT_BRANCH_COLOR).to_string(),
                head_commit_id: head_commit_id.clone(),
                created_from_commit_id: head_commit_id,
                created_at: now_ms,
                updated_at: now_ms,
                archived: false,
            };
            TransactionManager::commit(self, tx_for_work, None, commit_head_for_work, None)?;
            Ok(branch)
        })();

        match result {
            Ok(b) => Ok(b),
            Err(e) => Err(crate::operations::compensation_error(self, tx, e)),
        }
    }

    pub fn write_thumbnail(&self, commit_id: &str, bytes: &[u8]) -> io::Result<()> {
        validate_commit_id_component(commit_id)?;
        let path = self.root.join("thumbnails").join(format!("{commit_id}.jpg"));
        atomic_write(&path, bytes)
    }

    pub fn read_thumbnail(&self, commit_id: &str) -> Option<Vec<u8>> {
        if validate_commit_id_component(commit_id).is_err() {
            return None;
        }
        let path = self.root.join("thumbnails").join(format!("{commit_id}.jpg"));
        fs::read(path).ok()
    }
}
