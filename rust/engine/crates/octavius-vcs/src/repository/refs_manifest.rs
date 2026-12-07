//! Authoritative `refs.json` manifest conforming to §10.1, §10.6, and Invariant I17.

use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

fn cas_guard(repo_root: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let map_lock = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let key = fs::canonicalize(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
    let mut map = map_lock.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(map.entry(key).or_insert_with(|| Arc::new(Mutex::new(()))))
}

pub const REFS_MANIFEST_FILE: &str = "refs.json";

/// Maximum length of one ref id path component.
const MAX_REF_ID_BYTES: usize = 255;

/// Branch, milestone and safety ids each become ONE filesystem path component
/// under `refs/`. `refs.json` is persisted data and therefore adversarial:
/// anything that could change which directory the path resolves to is rejected
/// here, at the library boundary, not only at the current desktop caller.
fn validate_ref_id(kind: &str, id: &str) -> io::Result<()> {
    // Windows device names are reserved with any extension, so check the stem.
    let stem = id
        .split('.')
        .next()
        .unwrap_or(id)
        .trim_end()
        .to_ascii_uppercase();
    let windows_reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');

    let invalid = id.is_empty()
        || id.len() > MAX_REF_ID_BYTES
        || id == "."
        || id == ".."
        || id.contains('/')
        || id.contains('\\')
        || id.contains(':')
        || id.ends_with('.')
        || id.ends_with(' ')
        || id.chars().any(|c| c.is_control())
        || windows_reserved;
    if invalid {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid {kind} id {id:?}: must be one safe path component"),
        ));
    }
    Ok(())
}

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

/// Purpose of a safety reference. Safety pins are GC roots — they are NOT
/// rollback authorization by themselves. Only `rollback_pin`s extend rollback
/// eligibility, and only for their scoped branch and (when set) while
/// unexpired.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SafetyRef {
    pub commit: String,
    pub reason: String,
    pub created_at: i64,
    pub expires_at: Option<i64>,
    /// "rollback_pin" | "manual". Manifests written before this field existed
    /// derive the kind from `reason` (see `SafetyRef::authorizes_rollback`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Branch this pin authorizes rollback redo for (rollback pins only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope_branch: Option<String>,
    /// Transaction that created this pin (rollback pins only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_txn: Option<String>,
}

impl SafetyRef {
    pub const ROLLBACK_PIN_KIND: &'static str = "rollback_pin";
    pub const MANUAL_PIN_KIND: &'static str = "manual";

    /// A generic, user-created safety pin (GC root; never authorizes rollback).
    pub fn manual(commit: String, reason: String, created_at: i64, expires_at: Option<i64>) -> Self {
        Self {
            commit,
            reason,
            created_at,
            expires_at,
            kind: Some(Self::MANUAL_PIN_KIND.to_string()),
            scope_branch: None,
            source_txn: None,
        }
    }

    /// A rollback-originated safety pin scoped to `branch_id`. Authorizes
    /// rollback redo to this pin and its ancestry, only for that branch.
    pub fn rollback_pin(
        commit: String,
        branch_id: &str,
        txn_id: &str,
        created_at: i64,
    ) -> Self {
        Self {
            commit,
            reason: format!("branch_rollback:{branch_id}"),
            created_at,
            expires_at: None,
            kind: Some(Self::ROLLBACK_PIN_KIND.to_string()),
            scope_branch: Some(branch_id.to_string()),
            source_txn: Some(txn_id.to_string()),
        }
    }

    /// The branch this pin authorizes redo for, if any (typed, or legacy-derived).
    fn rollback_eligibility_branch(&self) -> Option<String> {
        match self.kind.as_deref() {
            Some(Self::ROLLBACK_PIN_KIND) => self.scope_branch.clone(),
            Some(_) => None,
            None => self.reason
                .strip_prefix("branch_rollback:")
                .map(|s| s.to_string()),
        }
    }

    /// True iff this pin authorizes rollback redo on `branch_id` at `now_ms`.
    /// Expired pins never authorize. Manual pins never authorize. Pins of any
    /// kind on other branches never authorize. Legacy pins whose reason is
    /// `branch_rollback:<branch>` are honored as rollback pins for that branch.
    pub fn authorizes_rollback(&self, branch_id: &str, now_ms: i64) -> bool {
        if self.expires_at.map(|e| e <= now_ms).unwrap_or(false) {
            return false;
        }
        self.rollback_eligibility_branch()
            .map(|b| b == branch_id)
            .unwrap_or(false)
    }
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
}

/// Marker prefix of the error returned when the refs manifest was DURABLY
/// published but the projections could not be rewritten afterwards. This
/// condition must NEVER route into compensation — the durable publication
/// is the committed state; the projections are rebuildable.
pub(crate) const REFS_PROJECTION_SYNC_LOST: &str = "RefsProjectionSyncLost";

/// True when `error` reports the post-publication projection-sync failure
/// class (durable publication happened; projections were not rewritten).
pub(crate) fn is_projection_sync_lost(error: &io::Error) -> bool {
    error.to_string().starts_with(REFS_PROJECTION_SYNC_LOST)
}

/// Test-only fault seam (M-5 Batch A): lets a crate-internal witness make the
/// projection rewrite fail deterministically for ONE repository root. Per-root,
/// single-shot — each armed repository root is consumed exactly once; root identities
/// are path-matched so unrelated concurrent tests never see it.
#[cfg(test)]
pub(crate) static PROJECTION_SYNC_FAILS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Arm the projection-sync fault for exactly `repo_root`.
#[cfg(test)]
pub(crate) fn arm_projection_sync_failure(repo_root: &Path) {
    PROJECTION_SYNC_FAILS
        .lock()
        .unwrap()
        .push(repo_root.to_string_lossy().into_owned());
}

/// Consume the fault. Returns true only if `repo_root` was armed, and disarms
/// it at that moment; other roots stay armed.
#[cfg(test)]
pub(crate) fn projection_sync_fails_take(repo_root: &Path) -> bool {
    let mut guard = PROJECTION_SYNC_FAILS.lock().unwrap();
    let target = repo_root.to_string_lossy().into_owned();
    if let Some(pos) = guard.iter().position(|r| r == &target) {
        guard.remove(pos);
        true
    } else {
        false
    }
}

/// Builds the marked error returned when the refs manifest is durable but a
/// projection cleanup or rewrite failed. The durable publication is the
/// committed state; projections are rebuildable artifacts.
fn projection_sync_lost(path: &Path, source: &io::Error) -> io::Error {
    io::Error::new(
        io::ErrorKind::Other,
        format!(
            "RefsProjectionSyncLost: refs.json was durably published but stale projection {path:?} could not be removed: {source}. The repository is blocked until reconciled; do not roll back the durable publication."
        ),
    )
}

impl RefsManifest {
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
        manifest.validate()?;
        Ok(manifest)
    }

    /// Deterministic canonical JSON used for evidence hashing ONLY.
    /// On-disk serialization is untouched by this method.
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::to_value(self).expect("RefsManifest must serialize to Value")
    }

    /// Canonical SHA-256 of this manifest (evidence hashing).
    pub fn canonical_hash(&self) -> io::Result<String> {
        crate::canonical::canonical_json_hash(&self.to_value())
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

    /// Full manifest validation: HEAD consistency plus every persisted id that
    /// is used as a filesystem path component. Must run before any projection
    /// write and on every load/save.
    pub fn validate(&self) -> io::Result<()> {
        self.validate_head_ref()?;
        if let Some(b) = &self.head.branch {
            validate_ref_id("HEAD branch", b)?;
        }
        for id in self.branches.keys() {
            validate_ref_id("branch", id)?;
        }
        for id in self.branch_meta.keys() {
            validate_ref_id("branch metadata", id)?;
        }
        for id in self.milestones.keys() {
            validate_ref_id("milestone", id)?;
        }
        for id in self.milestone_meta.keys() {
            validate_ref_id("milestone metadata", id)?;
        }
        for id in self.safety.keys() {
            validate_ref_id("safety reference", id)?;
        }
        Ok(())
    }

    /// Shared persistence tail: validates, atomically replaces `refs.json`,
    /// then rewrites the projections. The manifest is DURABLE the moment
    /// `atomic_write` returns; a subsequent projection failure is a distinct,
    /// marked failure class that must never route into compensation.
    fn persist_locked(&mut self, repo_root: &Path) -> io::Result<()> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(&self)?;
        atomic_write(&repo_root.join(REFS_MANIFEST_FILE), &bytes)?;
        if let Err(sync_err) = self.sync_projections(repo_root) {
            let msg = format!(
                "RefsProjectionSyncLost: refs.json was durably published at generation {} \
                 but the refs projections could not be rewritten: {}. The repository is \
                 blocked until reconciled; do not roll back the durable publication.",
                self.generation, sync_err
            );
            return Err(io::Error::new(io::ErrorKind::Other, msg));
        }
        Ok(())
    }

    /// Saves with on-disk compare-and-swap against the expected before-image:
    /// the on-disk manifest must be exactly `expected_generation` AND hash to
    /// `expected_before_hash` (canonical encoding, not the raw file bytes).
    /// This is the publication boundary's mutation barrier — a manifest that
    /// drifted since the caller loaded it is rejected instead of overwritten.
    pub(crate) fn save_verified(
        &mut self,
        repo_root: &Path,
        expected_generation: u64,
        expected_before_hash: &str,
    ) -> io::Result<()> {
        // The new image must be strictly monotonic with respect to the on-disk generation.
        if self.generation <= expected_generation {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "NonMonotonicGeneration: new generation {} must be > expected {}",
                    self.generation, expected_generation
                ),
            ));
        }
        // Re-read the on-disk manifest and persist inside the same per-repo
        // serialization window so concurrent in-process CAS checks cannot
        // race between load and atomic rename.
        let mutex = cas_guard(repo_root);
        let _cas_guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
        let on_disk = Self::load(repo_root)?;
        if on_disk.generation != expected_generation {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "RefsManifestCasMismatch: on-disk manifest is at generation {}, \
                     expected {}; refusing to overwrite an intervening publication.",
                    on_disk.generation, expected_generation
                ),
            ));
        }
        let on_disk_hash = on_disk.canonical_hash()?;
        if on_disk_hash != expected_before_hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "RefsManifestCasMismatch: on-disk manifest content drifted \
                     (expected hash {expected_before_hash}, found {on_disk_hash}); \
                     refusing to overwrite an intervening publication."
                ),
            ));
        }
        self.validate_head_ref()?;
        self.persist_locked(repo_root)
    }

    pub fn save(
        &mut self,
        repo_root: &Path,
        expected_generation: Option<u64>,
    ) -> io::Result<()> {
        self.validate_head_ref()?;
        let mutex = cas_guard(repo_root);
        let _cas_guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(exp) = expected_generation {
            // On-disk CAS: the manifest on disk must be exactly the generation
            // the caller observed. Monotonicity of the NEW value is enforced
            // separately below.
            let on_disk = Self::load(repo_root)?;
            if on_disk.generation != exp {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "RefsManifestCasMismatch: on-disk manifest is at generation {}, \
                         expected {}; refusing to overwrite an intervening publication.",
                        on_disk.generation, exp
                    ),
                ));
            }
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
        self.persist_locked(repo_root)
    }

    pub fn sync_projections(&self, repo_root: &Path) -> io::Result<()> {
        // Defense in depth: never derive a filesystem path from an id that has
        // not been validated, even when the manifest was built in memory.
        self.validate()?;
        #[cfg(test)]
        {
            if crate::repository::refs_manifest::projection_sync_fails_take(repo_root) {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "injected refs projection sync failure (M-5 fault seam)",
                ));
            }
        }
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
                fs::remove_file(&ref_path).map_err(|e| projection_sync_lost(&ref_path, &e))?;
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
        for entry in fs::read_dir(&milestones_dir).map_err(|e| projection_sync_lost(&milestones_dir, &e))? {
            let entry = entry.map_err(|e| projection_sync_lost(&milestones_dir, &e))?;
            let file_name = entry.file_name().to_string_lossy().to_string();
            let base_id = file_name.strip_suffix(".meta.json").unwrap_or(&file_name);
            if !self.milestones.contains_key(base_id) {
                fs::remove_file(entry.path()).map_err(|e| projection_sync_lost(&entry.path(), &e))?;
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
        for entry in fs::read_dir(&safety_dir).map_err(|e| projection_sync_lost(&safety_dir, &e))? {
            let entry = entry.map_err(|e| projection_sync_lost(&safety_dir, &e))?;
            let file_name = entry.file_name().to_string_lossy().to_string();
            let base_id = file_name.strip_suffix(".meta.json").unwrap_or(&file_name);
            if !self.safety.contains_key(base_id) {
                fs::remove_file(entry.path()).map_err(|e| projection_sync_lost(&entry.path(), &e))?;
            }
        }

        Ok(())
    }
}
