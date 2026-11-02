//! Version control repository storage, references, milestones, and reflogs.
//!
//! Organizes objects under `<project_dir>/.octavius-vcs/`:
//! - Content-addressed snapshots (`objects/snapshots/ab/cdef...`)
//! - Content-addressed commits (`objects/commits/ef/1234...`)
//! - Lightweight metadata summaries (`metadata/summaries/ef/1234.json`)
//! - Mutable branch refs (`refs/heads/<id>`)
//! - Independent milestone references (`refs/milestones/<id>.json`)
//! - Reflog audit trails (`reflog/heads/<id>`)
//! - Atomic transaction logs (`transactions/`)

use crate::objects::{
    BranchRef, CommitObject, CommitSummary, MilestoneRef, ReflogEntry, SnapshotObject,
};
use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const VCS_DIR: &str = ".octavius-vcs";
pub const REPO_META_FILE: &str = "repository.json";
pub const HEAD_FILE: &str = "HEAD";
pub const DEFAULT_BRANCH_NAME: &str = "Main";
pub const DEFAULT_BRANCH_COLOR: &str = "#4ECDC4"; // Teal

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

impl Repository {
    /// Initializes a new repository inside `<project_dir>/.octavius-vcs/` if not present,
    /// or opens the existing one.
    pub fn open_or_init(project_dir: &Path, project_id: &str) -> io::Result<Self> {
        let repo_root = project_dir.join(VCS_DIR);
        if repo_root.join(REPO_META_FILE).exists() {
            Self::open(project_dir)
        } else {
            Self::init(project_dir, project_id)
        }
    }

    /// Initializes a new repository.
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

        // Create initial default branch
        let main_branch_id = "main".to_string();
        let main_branch = BranchRef {
            id: main_branch_id.clone(),
            name: DEFAULT_BRANCH_NAME.to_string(),
            color: DEFAULT_BRANCH_COLOR.to_string(),
            head_commit_id: None, // Nullable initially
            created_from_commit_id: None,
            created_at: now_ms,
            updated_at: now_ms,
            archived: false,
        };

        let branch_bytes = serde_json::to_vec_pretty(&main_branch)?;
        atomic_write(
            &root.join(format!("refs/heads/{main_branch_id}.meta.json")),
            &branch_bytes,
        )?;

        // Write HEAD pointing to main branch
        let head_content = format!("refs/heads/{main_branch_id}\n");
        atomic_write(&root.join(HEAD_FILE), head_content.as_bytes())?;

        Ok(Self {
            root,
            project_dir: project_dir.to_path_buf(),
            meta,
        })
    }

    /// Opens an existing repository.
    pub fn open(project_dir: &Path) -> io::Result<Self> {
        let root = project_dir.join(VCS_DIR);
        let meta_path = root.join(REPO_META_FILE);
        if !meta_path.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Not an Octavius repository: {}", root.display()),
            ));
        }

        let meta_bytes = fs::read(&meta_path)?;
        let meta: RepoMetadata = serde_json::from_slice(&meta_bytes)?;

        Ok(Self {
            root,
            project_dir: project_dir.to_path_buf(),
            meta,
        })
    }

    // ──────────────────────────── OBJECT STORAGE ────────────────────────────

    fn object_path(&self, category: &str, hash: &str) -> PathBuf {
        let prefix = if hash.len() >= 2 { &hash[..2] } else { "xx" };
        let rest = if hash.len() >= 2 { &hash[2..] } else { hash };
        self.root.join("objects").join(category).join(prefix).join(rest)
    }

    fn summary_path(&self, hash: &str) -> PathBuf {
        let prefix = if hash.len() >= 2 { &hash[..2] } else { "xx" };
        let rest = if hash.len() >= 2 { &hash[2..] } else { hash };
        self.root.join("metadata/summaries").join(prefix).join(format!("{rest}.json"))
    }

    /// Writes a content-addressed snapshot object. Skips write if already present (dedup).
    pub fn write_snapshot(&self, snapshot: &SnapshotObject) -> io::Result<()> {
        let path = self.object_path("snapshots", &snapshot.uncompressed_sha256);
        if path.is_file() {
            return Ok(()); // Deduplicated!
        }
        let bytes = serde_json::to_vec(snapshot)?;
        atomic_write(&path, &bytes)
    }

    /// Reads a snapshot object by its uncompressed SHA-256 hash.
    pub fn read_snapshot(&self, hash: &str) -> io::Result<SnapshotObject> {
        let path = self.object_path("snapshots", hash);
        let bytes = fs::read(path)?;
        let snap: SnapshotObject = serde_json::from_slice(&bytes)?;
        Ok(snap)
    }

    /// Writes an immutable commit object.
    pub fn write_commit(&self, commit: &CommitObject) -> io::Result<()> {
        let path = self.object_path("commits", &commit.id);
        if path.is_file() {
            return Ok(());
        }
        let bytes = serde_json::to_vec_pretty(commit)?;
        atomic_write(&path, &bytes)
    }

    /// Reads a commit object by ID.
    pub fn read_commit(&self, commit_id: &str) -> io::Result<CommitObject> {
        let path = self.object_path("commits", commit_id);
        let bytes = fs::read(path)?;
        let commit: CommitObject = serde_json::from_slice(&bytes)?;
        Ok(commit)
    }

    /// Writes a lightweight commit summary.
    pub fn write_summary(&self, summary: &CommitSummary) -> io::Result<()> {
        let path = self.summary_path(&summary.commit_id);
        let bytes = serde_json::to_vec_pretty(summary)?;
        atomic_write(&path, &bytes)
    }

    /// Reads a lightweight commit summary.
    pub fn read_summary(&self, commit_id: &str) -> io::Result<CommitSummary> {
        let path = self.summary_path(commit_id);
        let bytes = fs::read(path)?;
        let summary: CommitSummary = serde_json::from_slice(&bytes)?;
        Ok(summary)
    }

    // ──────────────────────────── HEAD & BRANCHES ────────────────────────────

    /// Returns the relative ref target pointed to by HEAD (e.g. `refs/heads/main`).
    pub fn get_head_target(&self) -> io::Result<String> {
        let content = fs::read_to_string(self.root.join(HEAD_FILE))?;
        Ok(content.trim().to_string())
    }

    /// Gets the active branch ref pointed to by HEAD.
    pub fn get_head_branch(&self) -> io::Result<BranchRef> {
        let target = self.get_head_target()?;
        let branch_id = target
            .strip_prefix("refs/heads/")
            .unwrap_or(&target)
            .to_string();
        self.get_branch(&branch_id)
    }

    /// Switches the active HEAD pointer to point to `branch_id`.
    pub fn set_head_branch(&self, branch_id: &str) -> io::Result<()> {
        // Verify branch exists first
        let _ = self.get_branch(branch_id)?;
        let content = format!("refs/heads/{branch_id}\n");
        atomic_write(&self.root.join(HEAD_FILE), content.as_bytes())
    }

    /// Retrieves branch metadata by ID.
    pub fn get_branch(&self, branch_id: &str) -> io::Result<BranchRef> {
        let meta_path = self.root.join(format!("refs/heads/{branch_id}.meta.json"));
        let bytes = fs::read(meta_path)?;
        let branch: BranchRef = serde_json::from_slice(&bytes)?;
        Ok(branch)
    }

    /// Lists all branches.
    pub fn list_branches(&self) -> io::Result<Vec<BranchRef>> {
        let heads_dir = self.root.join("refs/heads");
        let mut branches = Vec::new();
        if let Ok(entries) = fs::read_dir(heads_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if file_name.ends_with(".meta.json") {
                    if let Ok(bytes) = fs::read(&path) {
                        if let Ok(branch) = serde_json::from_slice::<BranchRef>(&bytes) {
                            branches.push(branch);
                        }
                    }
                }
            }
        }
        branches.sort_by_key(|a| a.created_at);
        Ok(branches)
    }

    /// Updates the head commit of a branch and records an entry in the branch's reflog.
    pub fn update_branch_head(
        &self,
        branch_id: &str,
        new_commit_id: &str,
        action: &str,
        message: Option<&str>,
    ) -> io::Result<()> {
        let mut branch = self.get_branch(branch_id)?;
        let old_commit = branch.head_commit_id.clone();

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        branch.head_commit_id = Some(new_commit_id.to_string());
        branch.updated_at = now_ms;

        // 1. Write plain ref
        let ref_path = self.root.join(format!("refs/heads/{branch_id}"));
        atomic_write(&ref_path, format!("{new_commit_id}\n").as_bytes())?;

        // 2. Write metadata ref
        let meta_path = self.root.join(format!("refs/heads/{branch_id}.meta.json"));
        let meta_bytes = serde_json::to_vec_pretty(&branch)?;
        atomic_write(&meta_path, &meta_bytes)?;

        // 3. Append to reflog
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

    /// Creates a new branch diverging from `from_commit_id`.
    pub fn create_branch(
        &self,
        name: &str,
        from_commit_id: Option<&str>,
        color: Option<&str>,
    ) -> io::Result<BranchRef> {
        let branch_id = uuid::Uuid::new_v4().to_string();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let branch = BranchRef {
            id: branch_id.clone(),
            name: name.to_string(),
            color: color.unwrap_or(DEFAULT_BRANCH_COLOR).to_string(),
            head_commit_id: from_commit_id.map(|s| s.to_string()),
            created_from_commit_id: from_commit_id.map(|s| s.to_string()),
            created_at: now_ms,
            updated_at: now_ms,
            archived: false,
        };

        if let Some(commit_id) = from_commit_id {
            let ref_path = self.root.join(format!("refs/heads/{branch_id}"));
            atomic_write(&ref_path, format!("{commit_id}\n").as_bytes())?;
        }

        let meta_path = self.root.join(format!("refs/heads/{branch_id}.meta.json"));
        let meta_bytes = serde_json::to_vec_pretty(&branch)?;
        atomic_write(&meta_path, &meta_bytes)?;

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

        Ok(branch)
    }

    // ──────────────────────────── REFLOG ────────────────────────────

    pub fn append_reflog(&self, branch_id: &str, entry: &ReflogEntry) -> io::Result<()> {
        let reflog_path = self.root.join(format!("reflog/heads/{branch_id}"));
        if let Some(parent) = reflog_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let line = serde_json::to_string(entry)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&reflog_path)?;
        writeln!(file, "{line}")?;
        file.sync_all()?;
        Ok(())
    }

    pub fn read_reflog(&self, branch_id: &str) -> io::Result<Vec<ReflogEntry>> {
        let reflog_path = self.root.join(format!("reflog/heads/{branch_id}"));
        if !reflog_path.is_file() {
            return Ok(Vec::new());
        }

        let file = fs::File::open(&reflog_path)?;
        let reader = BufReader::new(file);
        let mut entries = Vec::new();
        for line in reader.lines().map_while(Result::ok) {
            if let Ok(entry) = serde_json::from_str::<ReflogEntry>(&line) {
                entries.push(entry);
            }
        }
        Ok(entries)
    }

    // ──────────────────────────── MILESTONES ────────────────────────────

    pub fn create_milestone(
        &self,
        commit_id: &str,
        name: &str,
        protected: bool,
        description: Option<&str>,
    ) -> io::Result<MilestoneRef> {
        let id = uuid::Uuid::new_v4().to_string();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let milestone = MilestoneRef {
            id: id.clone(),
            name: name.to_string(),
            commit_id: commit_id.to_string(),
            created_at: now_ms,
            protected,
            description: description.map(|s| s.to_string()),
        };

        let path = self.root.join(format!("refs/milestones/{id}.json"));
        let bytes = serde_json::to_vec_pretty(&milestone)?;
        atomic_write(&path, &bytes)?;

        Ok(milestone)
    }

    pub fn delete_milestone(&self, milestone_id: &str) -> io::Result<()> {
        let path = self.root.join(format!("refs/milestones/{milestone_id}.json"));
        if path.is_file() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn list_milestones(&self) -> io::Result<Vec<MilestoneRef>> {
        let dir = self.root.join("refs/milestones");
        let mut list = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(bytes) = fs::read(&path) {
                        if let Ok(milestone) = serde_json::from_slice::<MilestoneRef>(&bytes) {
                            list.push(milestone);
                        }
                    }
                }
            }
        }
        list.sort_by_key(|a| a.created_at);
        Ok(list)
    }

    // ──────────────────────────── THUMBNAILS ────────────────────────────

    pub fn write_thumbnail(&self, commit_id: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.root.join(format!("thumbnails/{commit_id}.jpg"));
        atomic_write(&path, bytes)
    }

    pub fn read_thumbnail(&self, commit_id: &str) -> Option<Vec<u8>> {
        let path = self.root.join(format!("thumbnails/{commit_id}.jpg"));
        fs::read(path).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_repo_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("octavius-repo-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn repository_init_and_head() {
        let proj_dir = temp_repo_dir("init");
        let repo = Repository::init(&proj_dir, "proj-123").unwrap();

        assert_eq!(repo.meta.project_id, "proj-123");
        let head = repo.get_head_branch().unwrap();
        assert_eq!(head.name, "Main");
        assert!(head.head_commit_id.is_none());

        let branches = repo.list_branches().unwrap();
        assert_eq!(branches.len(), 1);

        let _ = fs::remove_dir_all(&proj_dir);
    }

    #[test]
    fn branch_head_update_and_reflog() {
        let proj_dir = temp_repo_dir("branch");
        let repo = Repository::init(&proj_dir, "proj-456").unwrap();

        let head = repo.get_head_branch().unwrap();
        repo.update_branch_head(&head.id, "commit-aaa", "save_version", Some("First save"))
            .unwrap();

        let updated_head = repo.get_head_branch().unwrap();
        assert_eq!(updated_head.head_commit_id.as_deref(), Some("commit-aaa"));

        let log = repo.read_reflog(&head.id).unwrap();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].new_commit_id.as_deref(), Some("commit-aaa"));

        let _ = fs::remove_dir_all(&proj_dir);
    }
}
