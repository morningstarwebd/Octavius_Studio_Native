//! The persistent artifact store.
//!
//! # Authority
//!
//! The INDEX is authoritative. An artifact with no index entry is
//! unreferenced garbage and is removed at startup reconciliation. The
//! artifact rename and the index swap are TWO operations, not one
//! transaction — that is stated honestly and recovered from, not papered
//! over.
//!
//! # Lock discipline
//!
//! * The playback path reads an IMMUTABLE `Arc<IndexSnapshot>` through a
//!   read lock. It never takes the write lock, and never touches the disk.
//! * Every disk write happens on the caller's thread but OUTSIDE any lock
//!   the playback path can touch: the write lock is taken only to swap the
//!   in-memory snapshot.
//!
//! # Windows index replacement
//!
//! `std::fs::rename` on Windows maps to
//! `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`, which DOES replace an existing
//! file — but it FAILS if the target is held open by another handle without
//! `FILE_SHARE_DELETE`, and `std` offers no directory fsync, so the rename
//! is not durable against a power loss the way a POSIX `fsync(dir)` would
//! be.
//!
//! Strategy: write temp → `sync_all` the FILE → rename with bounded retry.
//! On retry exhaustion the commit FAILS LOUDLY and the OLD index stays in
//! place. That is safe: the index is authoritative, the new artifact is an
//! orphan, and startup reconciliation removes it.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use octavius_media::media_hash::Sha256;

use crate::error::PreviewError;
use crate::key::PreviewSegmentKey;
use crate::manifest::{PersistedArtifactStatus, PreviewSegmentManifest};
use crate::time::FrameRange;

/// The index file name inside the cache root.
pub const INDEX_FILE_NAME: &str = "index.json";
/// The index schema version. Bump when the on-disk index layout changes.
pub const INDEX_SCHEMA_VERSION: u32 = 1;
/// How many times an index replacement is retried before failing.
pub const INDEX_REPLACE_RETRIES: u32 = 5;
/// The pause between index replacement attempts.
pub const INDEX_REPLACE_BACKOFF: std::time::Duration = std::time::Duration::from_millis(25);

/// The disk budget and safety policy for the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CachePolicy {
    /// The maximum bytes the cache may occupy on disk.
    pub max_bytes: u64,
    /// The free space that must remain on the volume. The cache never eats
    /// into it.
    pub reserved_bytes: u64,
    /// How many segments may be pinned by an active reader at once.
    pub max_pins: usize,
}

impl Default for CachePolicy {
    fn default() -> Self {
        Self {
            // 10 GiB.
            max_bytes: 10 * 1024 * 1024 * 1024,
            // 2 GiB reserved for the OS and the user's other work.
            reserved_bytes: 2 * 1024 * 1024 * 1024,
            max_pins: 8,
        }
    }
}

/// Reports the free bytes on the volume that holds the cache.
///
/// The shell supplies this (it already has the platform APIs); the crate
/// stays free of platform dependencies.
pub type FreeSpaceProbe = Arc<dyn Fn() -> Option<u64> + Send + Sync>;

/// One entry of the on-disk index.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    /// The manifest.
    pub manifest: PreviewSegmentManifest,
    /// The last time this segment was served. Checkpointed, not written on
    /// every frame.
    #[serde(default)]
    pub last_accessed_unix_ms: u64,
}

/// The on-disk index file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexFile {
    pub version: u32,
    pub segments: Vec<IndexEntry>,
}

/// An immutable snapshot of the index.
#[derive(Debug, Clone, Default)]
pub struct IndexSnapshot {
    pub segments: HashMap<PreviewSegmentKey, IndexEntry>,
    pub total_bytes: u64,
}

impl IndexSnapshot {
    /// The servable manifests.
    pub fn servable(&self) -> impl Iterator<Item = &IndexEntry> {
        self.segments.values().filter(|e| e.manifest.is_servable())
    }
}

/// The persistent artifact store.
pub struct PreviewArtifactStore {
    root: PathBuf,
    policy: CachePolicy,
    free_space: Option<FreeSpaceProbe>,
    snapshot: RwLock<Arc<IndexSnapshot>>,
    /// Segments pinned by an active reader. Eviction skips them.
    ///
    /// Shared with every outstanding [`ReaderLease`] through an `Arc`, so
    /// a lease can unpin without borrowing the store.
    pins: Arc<RwLock<HashMap<PreviewSegmentKey, u32>>>,
    /// In-memory access times. Checkpointed into the index, never written
    /// per frame.
    access_times: RwLock<HashMap<PreviewSegmentKey, u64>>,
    last_checkpoint_unix_ms: AtomicU64,
    /// Set when the store refuses to write (single-instance enforcement, or
    /// a read-only mount).
    read_only: AtomicBool,
}

impl PreviewArtifactStore {
    /// Open (or create) a store rooted at `root`.
    pub fn open(root: PathBuf, policy: CachePolicy) -> Result<Self, PreviewError> {
        fs::create_dir_all(root.join("artifacts"))?;
        fs::create_dir_all(root.join("tmp"))?;
        let store = Self {
            root,
            policy,
            free_space: None,
            snapshot: RwLock::new(Arc::new(IndexSnapshot::default())),
            pins: Arc::new(RwLock::new(HashMap::new())),
            access_times: RwLock::new(HashMap::new()),
            last_checkpoint_unix_ms: AtomicU64::new(0),
            read_only: AtomicBool::new(false),
        };
        store.load_index()?;
        store.reconcile()?;
        Ok(store)
    }

    /// Supply the volume free-space probe.
    pub fn with_free_space_probe(mut self, probe: FreeSpaceProbe) -> Self {
        self.free_space = Some(probe);
        self
    }

    /// The cache root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The policy.
    pub fn policy(&self) -> &CachePolicy {
        &self.policy
    }

    /// Mark the store read-only. Writes fail; reads keep working.
    pub fn set_read_only(&self, read_only: bool) {
        self.read_only.store(read_only, Ordering::Release);
    }

    /// True when the store refuses writes.
    pub fn is_read_only(&self) -> bool {
        self.read_only.load(Ordering::Acquire)
    }

    /// The current index snapshot. Cheap.
    pub fn snapshot(&self) -> Arc<IndexSnapshot> {
        self.snapshot.read().clone()
    }

    /// The manifest of a servable segment, if there is one.
    pub fn lookup(&self, key: &PreviewSegmentKey) -> Option<PreviewSegmentManifest> {
        self.snapshot()
            .segments
            .get(key)
            .filter(|e| e.manifest.is_servable())
            .map(|e| e.manifest.clone())
    }

    /// The absolute path of a segment's artifact.
    pub fn artifact_path(&self, manifest: &PreviewSegmentManifest) -> PathBuf {
        self.root.join(&manifest.artifact_relative_path)
    }

    /// A temp path for an in-flight artifact.
    pub fn temp_path(&self, job_id: &str, frames: FrameRange) -> PathBuf {
        let safe: String = job_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        self.root.join("tmp").join(format!(
            "{}_{:08}_{:08}.tmp",
            if safe.is_empty() { "job" } else { &safe },
            frames.start_inclusive.max(0),
            frames.end_exclusive.max(0)
        ))
    }

    /// The directory that holds one sequence's artifacts.
    fn sequence_dir(&self, sequence_id: &str) -> PathBuf {
        self.root
            .join("artifacts")
            .join(sanitize_component(sequence_id))
    }

    // -- reconciliation ---------------------------------------------------

    /// Load the index from disk. A missing index is an empty index; a
    /// corrupt index is a hard error (we must not silently discard a
    /// user's cache silently and then write over it).
    fn load_index(&self) -> Result<(), PreviewError> {
        let path = self.root.join(INDEX_FILE_NAME);
        if !path.exists() {
            return Ok(());
        }
        let bytes = fs::read(&path).map_err(|e| PreviewError::io(&path, e))?;
        if bytes.is_empty() {
            return Ok(());
        }
        let file: IndexFile = serde_json::from_slice(&bytes)
            .map_err(|e| PreviewError::CorruptIndex(format!("{}: {e}", path.display())))?;
        if file.version != INDEX_SCHEMA_VERSION {
            // A schema change invalidates the whole index. The artifacts
            // become unreferenced garbage and are removed by reconcile().
            *self.snapshot.write() = Arc::new(IndexSnapshot::default());
            return Ok(());
        }
        let mut segments = HashMap::new();
        let mut total_bytes = 0u64;
        for entry in file.segments {
            total_bytes = total_bytes.saturating_add(entry.manifest.byte_length);
            segments.insert(entry.manifest.key.clone(), entry);
        }
        *self.snapshot.write() = Arc::new(IndexSnapshot {
            segments,
            total_bytes,
        });
        Ok(())
    }

    /// Remove artifacts that the index does not reference, and drop index
    /// entries whose artifact is missing or corrupt.
    pub fn reconcile(&self) -> Result<ReconcileReport, PreviewError> {
        let mut report = ReconcileReport::default();
        let snapshot = self.snapshot();

        // 1. Index entries whose artifact is gone or does not match its
        //    checksum are dropped.
        let mut survivors = HashMap::new();
        let mut total_bytes = 0u64;
        for (key, entry) in snapshot.segments.iter() {
            let path = self.artifact_path(&entry.manifest);
            if !path.exists() {
                report.dropped_missing.push(key.clone());
                continue;
            }
            if entry.manifest.status.is_servable() {
                match sha256_of_file(&path) {
                    Ok(digest) if digest == entry.manifest.content_sha256 => {}
                    Ok(_) => {
                        report.dropped_corrupt.push(key.clone());
                        continue;
                    }
                    Err(_) => {
                        report.dropped_corrupt.push(key.clone());
                        continue;
                    }
                }
            }
            total_bytes = total_bytes.saturating_add(entry.manifest.byte_length);
            survivors.insert(key.clone(), entry.clone());
        }

        // 2. Artifacts with no index entry are garbage. The scan is
        //    recursive: segments live nested below the sequence/profile
        //    directories.
        let artifacts_root = self.root.join("artifacts");
        let mut referenced_stems: Vec<String> =
            survivors.keys().map(|key| key.artifact_stem()).collect();
        referenced_stems.sort_unstable();
        let removed = remove_unreferenced_files(&artifacts_root, &referenced_stems);
        report.removed_orphans = removed;

        // 3. Temp files are always garbage after a restart.
        let tmp_root = self.root.join("tmp");
        if tmp_root.exists() {
            if let Ok(files) = fs::read_dir(&tmp_root) {
                for file in files.flatten() {
                    let _ = fs::remove_file(file.path());
                    report.removed_temps += 1;
                }
            }
        }

        *self.snapshot.write() = Arc::new(IndexSnapshot {
            segments: survivors,
            total_bytes,
        });
        // The reconciled index must be durable, otherwise a crash re-runs
        // the same reconciliation (which is harmless but wasteful).
        self.persist_index()?;
        Ok(report)
    }

    // -- committing --------------------------------------------------------

    /// Publish a validated artifact.
    ///
    /// The artifact is moved into place first, then the index is updated.
    /// If the index swap fails, the artifact is an orphan and the OLD index
    /// remains authoritative — the segment is simply not cached.
    pub fn commit(
        &self,
        temp_path: &Path,
        manifest: PreviewSegmentManifest,
        key: PreviewSegmentKey,
    ) -> Result<PreviewSegmentManifest, PreviewError> {
        if self.is_read_only() {
            return Err(PreviewError::Serialization(
                "the preview cache is read-only in this instance".into(),
            ));
        }

        // 1. Resolve the final path INSIDE the artifacts root.
        let sequence_dir = self.sequence_dir(&key.sequence_id);
        fs::create_dir_all(&sequence_dir).map_err(|e| PreviewError::io(&sequence_dir, e))?;
        let extension = if manifest.codec_id == "ffv1" {
            "mkv"
        } else {
            "mp4"
        };
        let relative = format!(
            "artifacts/{}/{}/{}.{}",
            sanitize_component(&key.sequence_id),
            &key.profile_hash[..16.min(key.profile_hash.len())],
            key.artifact_stem(),
            extension,
        );
        let final_path = self.root.join(&relative);
        self.assert_contained(&final_path)?;
        if let Some(parent) = final_path.parent() {
            fs::create_dir_all(parent).map_err(|e| PreviewError::io(parent, e))?;
        }

        // 2. Capacity: evict BEFORE the rename so the budget is never
        //    exceeded, even transiently.
        self.ensure_capacity(manifest.byte_length)?;

        // 3. Move the artifact into place (same volume → atomic rename).
        fs::rename(temp_path, &final_path).map_err(|e| PreviewError::io(&final_path, e))?;
        if let Ok(file) = fs::File::open(&final_path) {
            let _ = file.sync_all();
        }

        // 4. Update the index. The write lock is taken ONLY for the
        //    in-memory swap; the disk write happens outside it.
        let mut published = manifest.clone();
        published.artifact_relative_path = relative;
        published.status = PersistedArtifactStatus::Ready;
        published.committed_at_unix_ms = now_unix_ms();

        let mut snapshot = (*self.snapshot()).clone();
        snapshot.segments.insert(
            key.clone(),
            IndexEntry {
                manifest: published.clone(),
                last_accessed_unix_ms: published.committed_at_unix_ms,
            },
        );
        snapshot.total_bytes = snapshot
            .segments
            .values()
            .map(|e| e.manifest.byte_length)
            .sum();

        if let Err(error) = self.persist_snapshot(&snapshot) {
            // The index swap failed. The artifact is an orphan; remove it
            // so it cannot be mistaken for a cached segment later.
            let _ = fs::remove_file(&final_path);
            return Err(error);
        }

        *self.snapshot.write() = Arc::new(snapshot);
        self.access_times
            .write()
            .insert(key, published.committed_at_unix_ms);
        Ok(published)
    }

    /// Evict until the incoming artifact fits within BOTH the byte budget
    /// and the volume's free-space reserve.
    pub fn ensure_capacity(&self, incoming_bytes: u64) -> Result<(), PreviewError> {
        let snapshot = self.snapshot();
        let mut projected = snapshot.total_bytes.saturating_add(incoming_bytes);

        let over_budget = projected > self.policy.max_bytes;
        let under_reserve = self
            .free_bytes()
            .map(|free| free < self.policy.reserved_bytes);
        if !over_budget && !under_reserve.unwrap_or(false) {
            return Ok(());
        }

        // Evict least-recently-used, unpinned, servable entries.
        let pinned = self.pins.read();
        let mut candidates: Vec<(PreviewSegmentKey, u64, u64)> = snapshot
            .segments
            .values()
            .filter(|entry| entry.manifest.is_servable())
            .filter(|entry| !pinned.contains_key(&entry.manifest.key))
            .map(|entry| {
                let accessed = *self
                    .access_times
                    .read()
                    .get(&entry.manifest.key)
                    .unwrap_or(&entry.last_accessed_unix_ms);
                (
                    entry.manifest.key.clone(),
                    entry.manifest.byte_length,
                    accessed,
                )
            })
            .collect();
        drop(pinned);
        candidates.sort_by_key(|(_, _, accessed)| *accessed);

        for (key, byte_length, _) in candidates {
            if projected <= self.policy.max_bytes
                && self
                    .free_bytes()
                    .map(|free| free >= self.policy.reserved_bytes)
                    .unwrap_or(true)
            {
                break;
            }
            self.remove_artifact(&key)?;
            projected = projected.saturating_sub(byte_length);
        }

        if projected > self.policy.max_bytes {
            return Err(PreviewError::StorageFull {
                used: projected,
                limit: self.policy.max_bytes,
            });
        }
        if self
            .free_bytes()
            .map(|free| free < self.policy.reserved_bytes)
            .unwrap_or(false)
        {
            return Err(PreviewError::StorageFull {
                used: projected,
                limit: self.policy.reserved_bytes,
            });
        }
        Ok(())
    }

    /// Remove one artifact and its index entry.
    pub fn remove_artifact(&self, key: &PreviewSegmentKey) -> Result<(), PreviewError> {
        let Some(entry) = self.snapshot().segments.get(key).cloned() else {
            return Ok(());
        };
        let path = self.artifact_path(&entry.manifest);
        let _ = fs::remove_file(&path);

        let mut snapshot = (*self.snapshot()).clone();
        snapshot.segments.remove(key);
        snapshot.total_bytes = snapshot
            .segments
            .values()
            .map(|e| e.manifest.byte_length)
            .sum();
        self.persist_snapshot(&snapshot)?;
        *self.snapshot.write() = Arc::new(snapshot);
        self.access_times.write().remove(key);
        Ok(())
    }

    /// Mark a segment as quarantined. It leaves "green" immediately and is
    /// never served again.
    pub fn quarantine(&self, key: &PreviewSegmentKey, reason: &str) -> Result<(), PreviewError> {
        let mut snapshot = (*self.snapshot()).clone();
        let Some(entry) = snapshot.segments.get_mut(key) else {
            return Ok(());
        };
        entry.manifest.status = PersistedArtifactStatus::Quarantined {
            reason: reason.to_string(),
        };
        self.persist_snapshot(&snapshot)?;
        *self.snapshot.write() = Arc::new(snapshot);
        Ok(())
    }

    /// Remove every artifact and reset the index.
    pub fn clear(&self) -> Result<(), PreviewError> {
        let artifacts = self.root.join("artifacts");
        if artifacts.exists() {
            let _ = fs::remove_dir_all(&artifacts);
        }
        fs::create_dir_all(&artifacts).map_err(|e| PreviewError::io(&artifacts, e))?;
        let tmp = self.root.join("tmp");
        if tmp.exists() {
            let _ = fs::remove_dir_all(&tmp);
        }
        fs::create_dir_all(&tmp).map_err(|e| PreviewError::io(&tmp, e))?;
        let empty = IndexSnapshot::default();
        self.persist_snapshot(&empty)?;
        *self.snapshot.write() = Arc::new(empty);
        self.access_times.write().clear();
        Ok(())
    }

    // -- access times ------------------------------------------------------

    /// Record that a segment was served. In-memory only — writing the index
    /// on every playback frame would turn a read path into a write path.
    pub fn note_access(&self, key: &PreviewSegmentKey) {
        self.access_times.write().insert(key.clone(), now_unix_ms());
    }

    /// Checkpoint the in-memory access times into the index.
    ///
    /// Called at most every `CHECKPOINT_INTERVAL_MS`, and on shutdown.
    pub fn checkpoint_access_times(&self) -> Result<(), PreviewError> {
        let now = now_unix_ms();
        let last = self.last_checkpoint_unix_ms.load(Ordering::Acquire);
        if now.saturating_sub(last) < ACCESS_CHECKPOINT_INTERVAL_MS {
            return Ok(());
        }
        self.last_checkpoint_unix_ms.store(now, Ordering::Release);

        let access = self.access_times.read().clone();
        if access.is_empty() {
            return Ok(());
        }
        let mut snapshot = (*self.snapshot()).clone();
        let mut changed = false;
        for (key, accessed) in access {
            if let Some(entry) = snapshot.segments.get_mut(&key) {
                if entry.last_accessed_unix_ms != accessed {
                    entry.last_accessed_unix_ms = accessed;
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(());
        }
        self.persist_snapshot(&snapshot)?;
        *self.snapshot.write() = Arc::new(snapshot);
        Ok(())
    }

    // -- pins --------------------------------------------------------------

    /// Pin a segment so eviction cannot delete it while a reader has it
    /// open.
    pub fn pin(&self, key: &PreviewSegmentKey) -> Result<ReaderLease, PreviewError> {
        {
            let mut pins = self.pins.write();
            if pins.len() >= self.policy.max_pins && !pins.contains_key(key) {
                return Err(PreviewError::Serialization(
                    "too many pinned preview segments".into(),
                ));
            }
            *pins.entry(key.clone()).or_insert(0) += 1;
        }
        Ok(ReaderLease {
            key: key.clone(),
            pins: Arc::clone(&self.pins),
        })
    }

    /// The number of pinned segments.
    pub fn pin_count(&self) -> usize {
        self.pins.read().len()
    }

    // -- internals ---------------------------------------------------------

    /// Reject a path that escapes the cache root.
    ///
    /// LEXICAL containment. The candidate file may not exist yet (an
    /// artifact is validated only after the rename), so `canonicalize` on
    /// the whole path is unusable — on Windows it would also produce a
    /// `\\?\`-prefixed path that compared unequal to a plain root. Instead
    /// the path is normalized component-wise against the root and any
    /// component that would climb out (`..`) or jump anchor is rejected.
    pub fn assert_contained(&self, path: &Path) -> Result<(), PreviewError> {
        use std::path::Component;

        let escape = || PreviewError::PathEscape(path.to_path_buf());

        // The containment ROOT, made absolute without canonicalizing (the
        // root must exist, but canonicalize's `\\?\` prefix would break
        // lexical comparison against a non-canonicalized candidate).
        let root_abs = if self.root.is_absolute() {
            self.root.clone()
        } else {
            std::env::current_dir()
                .map_err(|e| PreviewError::io(&self.root, e))?
                .join(&self.root)
        };

        // Interpret a relative candidate against the root.
        let absolute = if path.is_absolute() {
            path.to_path_buf()
        } else {
            root_abs.join(path)
        };

        // Anchor: copy the leading prefix/root components verbatim.
        let mut normalized = PathBuf::new();
        let mut rest: Vec<Component> = Vec::new();
        let mut anchoring = true;
        for component in absolute.components() {
            if anchoring {
                match component {
                    Component::Prefix(_) | Component::RootDir => normalized.push(component),
                    _ => {
                        anchoring = false;
                        rest.push(component);
                    }
                }
            } else {
                rest.push(component);
            }
        }

        // Lexically normalize the remainder. A `..` must always have
        // something to pop, and the result must still be under the root.
        for component in rest {
            match component {
                Component::Normal(c) => normalized.push(c),
                Component::CurDir => {}
                Component::ParentDir => {
                    if normalized == root_abs || !normalized.pop() {
                        return Err(escape());
                    }
                }
                Component::Prefix(_) | Component::RootDir => return Err(escape()),
            }
        }

        if !normalized.starts_with(&root_abs) {
            return Err(escape());
        }
        Ok(())
    }

    fn free_bytes(&self) -> Option<u64> {
        self.free_space.as_ref().and_then(|probe| probe())
    }

    fn persist_index(&self) -> Result<(), PreviewError> {
        let snapshot = self.snapshot();
        self.persist_snapshot(&snapshot)
    }

    fn persist_snapshot(&self, snapshot: &IndexSnapshot) -> Result<(), PreviewError> {
        let file = IndexFile {
            version: INDEX_SCHEMA_VERSION,
            segments: snapshot.segments.values().cloned().collect(),
        };
        let bytes =
            serde_json::to_vec(&file).map_err(|e| PreviewError::Serialization(e.to_string()))?;

        let target = self.root.join(INDEX_FILE_NAME);
        let temp = self.root.join(format!("{INDEX_FILE_NAME}.tmp"));
        {
            let mut handle = fs::File::create(&temp).map_err(|e| PreviewError::io(&temp, e))?;
            handle
                .write_all(&bytes)
                .map_err(|e| PreviewError::io(&temp, e))?;
            handle.sync_all().map_err(|e| PreviewError::io(&temp, e))?;
        }

        let mut last_error = None;
        for _ in 0..INDEX_REPLACE_RETRIES {
            match fs::rename(&temp, &target) {
                Ok(()) => return Ok(()),
                Err(error) => {
                    last_error = Some(error);
                    std::thread::sleep(INDEX_REPLACE_BACKOFF);
                }
            }
        }
        let _ = fs::remove_file(&temp);
        Err(PreviewError::IndexSwapFailed {
            attempts: INDEX_REPLACE_RETRIES,
            source: last_error.unwrap_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::Other, "unknown rename failure")
            }),
        })
    }
}

/// How often the access times are checkpointed into the index.
pub const ACCESS_CHECKPOINT_INTERVAL_MS: u64 = 30_000;

/// A lease that keeps a segment alive while a reader has it open.
///
/// The lease holds an `Arc` to the store's pin table, so it can unpin
/// without borrowing the store — no raw pointers, no lifetime coupling.
pub struct ReaderLease {
    key: PreviewSegmentKey,
    pins: Arc<RwLock<HashMap<PreviewSegmentKey, u32>>>,
}

impl ReaderLease {
    /// The pinned key.
    pub fn key(&self) -> &PreviewSegmentKey {
        &self.key
    }
}

impl Drop for ReaderLease {
    fn drop(&mut self) {
        let mut pins = self.pins.write();
        if let Some(count) = pins.get_mut(&self.key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                pins.remove(&self.key);
            }
        }
    }
}

/// What a reconciliation found.
#[derive(Debug, Clone, Default)]
pub struct ReconcileReport {
    /// Index entries dropped because their artifact was missing.
    pub dropped_missing: Vec<PreviewSegmentKey>,
    /// Index entries dropped because their artifact did not match its
    /// checksum.
    pub dropped_corrupt: Vec<PreviewSegmentKey>,
    /// Artifact files removed because nothing referenced them.
    pub removed_orphans: u64,
    /// Temp files removed.
    pub removed_temps: u64,
}

/// The current unix time in milliseconds.
pub fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The SHA-256 of a file's contents, as lowercase hex.
pub fn sha256_of_file(path: &Path) -> Result<String, PreviewError> {
    use std::io::Read;
    let mut file = fs::File::open(path).map_err(|e| PreviewError::io(path, e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| PreviewError::io(path, e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.hex_digest())
}

/// Recursively delete files whose name is not referenced by any index
/// entry stem, and prune directories that become empty.
///
/// A file is REFERENCED when a surviving segment could still live under
/// that name. Directories are pruned from the leaves up so an empty
/// sequence/profile tree does not accumulate forever.
fn remove_unreferenced_files(dir: &Path, referenced_stems: &[String]) -> u64 {
    let mut removed = 0u64;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    // Directories first — deleting their files lets us prune them too.
    paths.sort_by_key(|path| path.is_file());
    for path in paths {
        if path.is_dir() {
            removed = removed.saturating_add(remove_unreferenced_files(&path, referenced_stems));
            // Prune empty directories.
            if dir_is_empty(&path) {
                let _ = fs::remove_dir(&path);
            }
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let referenced = referenced_stems
            .iter()
            .any(|stem| name.starts_with(stem.as_str()));
        if !referenced && fs::remove_file(&path).is_ok() {
            removed = removed.saturating_add(1);
        }
    }
    removed
}

fn dir_is_empty(path: &Path) -> bool {
    fs::read_dir(path)
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(false)
}

/// Reduce a string to a filesystem-safe component.
///
/// The sequence id may contain anything, so it is hashed rather than
/// escaped — a name that is safe on every filesystem and cannot collide
/// with a path traversal.
pub fn sanitize_component(value: &str) -> String {
    let digest = crate::canonical::sha256_hex(value.as_bytes());
    format!("seq_{}", &digest[..24])
}

/// The chunk ranges that a set of keys covers.
pub fn ranges_of(keys: impl Iterator<Item = PreviewSegmentKey>) -> Vec<FrameRange> {
    let mut ranges: Vec<FrameRange> = keys.map(|key| key.frames).collect();
    ranges.sort_by_key(|range| range.start_inclusive);
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::PreviewSegmentManifest;

    fn temp_root(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "octavius-preview-cache-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        path
    }

    fn key(frames: FrameRange) -> PreviewSegmentKey {
        PreviewSegmentKey {
            schema_version: 1,
            sequence_id: "seq".into(),
            frames,
            dependency_hash: "a".repeat(64),
            profile_hash: "b".repeat(64),
        }
    }

    fn manifest(key: PreviewSegmentKey, bytes: u64) -> PreviewSegmentManifest {
        PreviewSegmentManifest {
            key: key.clone(),
            artifact_relative_path: String::new(),
            codec_id: "h264".into(),
            width: 1280,
            height: 720,
            fps: crate::fps::FpsKey::from_fps(30.0).unwrap(),
            chunk_start_frame: key.frames.start_inclusive,
            chunk_end_frame_exclusive: key.frames.end_exclusive,
            expected_frame_count: key.frames.len() as u64,
            encoded_frame_count: key.frames.len() as u64,
            byte_length: bytes,
            content_sha256: String::new(),
            renderer_build_id: "test".into(),
            evaluated_scene_digest: String::new(),
            committed_at_unix_ms: now_unix_ms(),
            status: PersistedArtifactStatus::Ready,
        }
    }

    fn write_temp(
        store: &PreviewArtifactStore,
        key: &PreviewSegmentKey,
        payload: &[u8],
    ) -> PathBuf {
        let temp = store.temp_path("job", key.frames);
        fs::write(&temp, payload).unwrap();
        temp
    }

    #[test]
    fn commit_publishes_an_index_entry_and_the_artifact() {
        let root = temp_root("commit");
        let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
        let k = key(FrameRange::new(0, 60));
        let payload = b"hello preview segment";
        let temp = write_temp(&store, &k, payload);
        let mut m = manifest(k.clone(), payload.len() as u64);
        m.content_sha256 = sha256_of_file(&temp).unwrap();

        let published = store.commit(&temp, m, k.clone()).unwrap();
        assert!(published.artifact_relative_path.ends_with(".mp4"));
        assert!(root.join(&published.artifact_relative_path).exists());
        assert!(store.lookup(&k).is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_committed_segment_survives_a_restart() {
        let root = temp_root("restart");
        {
            let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
            let k = key(FrameRange::new(0, 60));
            let payload = b"persisted bytes";
            let temp = write_temp(&store, &k, payload);
            let mut m = manifest(k.clone(), payload.len() as u64);
            m.content_sha256 = sha256_of_file(&temp).unwrap();
            store.commit(&temp, m, k.clone()).unwrap();
        }
        // Reopen: the index is durable and the artifact survives.
        let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
        let k = key(FrameRange::new(0, 60));
        assert!(
            store.lookup(&k).is_some(),
            "the segment must survive a restart"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reconcile_drops_an_entry_whose_artifact_disappeared() {
        let root = temp_root("missing");
        let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
        let k = key(FrameRange::new(0, 60));
        let payload = b"vanishing";
        let temp = write_temp(&store, &k, payload);
        let mut m = manifest(k.clone(), payload.len() as u64);
        m.content_sha256 = sha256_of_file(&temp).unwrap();
        let published = store.commit(&temp, m, k.clone()).unwrap();
        fs::remove_file(root.join(&published.artifact_relative_path)).unwrap();

        let report = store.reconcile().unwrap();
        assert_eq!(report.dropped_missing.len(), 1);
        assert!(store.lookup(&k).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reconcile_drops_an_entry_whose_artifact_is_corrupt() {
        let root = temp_root("corrupt");
        let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
        let k = key(FrameRange::new(0, 60));
        let payload = b"original bytes";
        let temp = write_temp(&store, &k, payload);
        let mut m = manifest(k.clone(), payload.len() as u64);
        m.content_sha256 = sha256_of_file(&temp).unwrap();
        let published = store.commit(&temp, m, k.clone()).unwrap();
        fs::write(root.join(&published.artifact_relative_path), b"tampered").unwrap();

        let report = store.reconcile().unwrap();
        assert_eq!(report.dropped_corrupt.len(), 1);
        assert!(store.lookup(&k).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reconcile_removes_orphan_artifacts() {
        let root = temp_root("orphan");
        let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
        let orphan = store
            .root()
            .join("artifacts")
            .join("seq_x")
            .join("profile")
            .join("orphan.mp4");
        fs::create_dir_all(orphan.parent().unwrap()).unwrap();
        fs::write(&orphan, b"orphan").unwrap();

        let report = store.reconcile().unwrap();
        assert!(report.removed_orphans >= 1);
        assert!(!orphan.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn eviction_respects_the_byte_budget() {
        let root = temp_root("evict");
        let policy = CachePolicy {
            max_bytes: 1000,
            reserved_bytes: 0,
            max_pins: 8,
        };
        let store = PreviewArtifactStore::open(root.clone(), policy).unwrap();
        for i in 0..5i64 {
            let k = key(FrameRange::new(i * 60, i * 60 + 60));
            let payload = vec![b'x'; 100];
            let temp = write_temp(&store, &k, &payload);
            let mut m = manifest(k.clone(), payload.len() as u64);
            m.content_sha256 = sha256_of_file(&temp).unwrap();
            store.commit(&temp, m, k.clone()).unwrap();
        }
        assert!(
            store.snapshot().total_bytes <= 1000,
            "the cache must stay inside its byte budget"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_pinned_segment_is_never_evicted() {
        let root = temp_root("pin");
        let policy = CachePolicy {
            max_bytes: 1000,
            reserved_bytes: 0,
            max_pins: 8,
        };
        let store = PreviewArtifactStore::open(root.clone(), policy).unwrap();
        let k = key(FrameRange::new(0, 60));
        let payload = vec![b'x'; 100];
        let temp = write_temp(&store, &k, &payload);
        let mut m = manifest(k.clone(), payload.len() as u64);
        m.content_sha256 = sha256_of_file(&temp).unwrap();
        store.commit(&temp, m, k.clone()).unwrap();

        let lease = store.pin(&k).unwrap();
        for i in 1..20i64 {
            let other = key(FrameRange::new(i * 60, i * 60 + 60));
            let payload = vec![b'y'; 100];
            let temp = write_temp(&store, &other, &payload);
            let mut m = manifest(other.clone(), payload.len() as u64);
            m.content_sha256 = sha256_of_file(&temp).unwrap();
            let _ = store.commit(&temp, m, other.clone());
        }
        assert!(
            store.lookup(&k).is_some(),
            "a pinned segment must survive eviction"
        );
        drop(lease);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn path_containment_rejects_an_escape() {
        let root = temp_root("escape");
        let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
        let outside = root.join("..").join("outside.mp4");
        assert!(matches!(
            store.assert_contained(&outside),
            Err(PreviewError::PathEscape(_))
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn sanitize_component_is_filesystem_safe_and_stable() {
        let a = sanitize_component("../../etc/passwd");
        let b = sanitize_component("../../etc/passwd");
        assert_eq!(a, b);
        assert!(a.starts_with("seq_"));
        assert!(!a.contains('/'));
        assert!(!a.contains('\\'));
        assert_ne!(a, sanitize_component("other"));
    }

    #[test]
    fn a_quarantined_segment_is_not_servable() {
        let root = temp_root("quarantine");
        let store = PreviewArtifactStore::open(root.clone(), CachePolicy::default()).unwrap();
        let k = key(FrameRange::new(0, 60));
        let payload = b"bytes";
        let temp = write_temp(&store, &k, payload);
        let mut m = manifest(k.clone(), payload.len() as u64);
        m.content_sha256 = sha256_of_file(&temp).unwrap();
        store.commit(&temp, m, k.clone()).unwrap();
        assert!(store.lookup(&k).is_some());

        store.quarantine(&k, "decode failed").unwrap();
        assert!(
            store.lookup(&k).is_none(),
            "a quarantined segment must leave green immediately"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
