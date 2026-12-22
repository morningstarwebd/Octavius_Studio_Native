//! S4 Three-level Media Registry (`02_AUTHORITATIVE_CONTRACTS.md` §C2).
//!
//! - `MediaBlob`: physical bytes (`content_hash`, `physical_path`, `byte_length`)
//! - `MediaAsset`: logical asset (`asset_id`, `blob_id`, metadata, provenance, derivation)
//! - `MediaReference`: who uses it (`project_id`, `asset_id`, `owner_type`, `owner_id`)
//!
//! Two assets may share one blob; deleting an asset removes it only when no
//! `MediaReference` remains; GC frees a blob only when no `MediaAsset` references it.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaBlob {
    pub content_hash: String,
    pub physical_path: PathBuf,
    pub byte_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DerivationType {
    Original,
    ExtractedAudio,
    Proxy,
    CleanedAudio,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OwnerType {
    Clip,
    VcsSnapshot,
    HistoryEntry,
    RecoveryJournal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaAssetEntry {
    pub asset_id: String,
    pub blob_id: String,
    pub duration_ms: Option<u64>,
    pub provenance: String,
    pub source_asset_id: Option<String>,
    pub derivation_type: DerivationType,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaReference {
    pub project_id: String,
    pub asset_id: String,
    pub owner_type: OwnerType,
    pub owner_id: String,
}

#[derive(Debug, Default)]
pub struct ThreeLevelMediaRegistry {
    blobs: HashMap<String, MediaBlob>,
    assets: HashMap<String, MediaAssetEntry>,
    references: HashSet<MediaReference>,
}

impl ThreeLevelMediaRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_blob(&mut self, blob: MediaBlob) {
        self.blobs.entry(blob.content_hash.clone()).or_insert(blob);
    }

    pub fn register_asset(&mut self, asset: MediaAssetEntry) -> Result<(), String> {
        if !self.blobs.contains_key(&asset.blob_id) {
            return Err(format!("missing blob '{}' for asset '{}'", asset.blob_id, asset.asset_id));
        }
        self.assets.insert(asset.asset_id.clone(), asset);
        Ok(())
    }

    pub fn add_reference(&mut self, r: MediaReference) -> Result<(), String> {
        if !self.assets.contains_key(&r.asset_id) {
            return Err(format!("missing asset '{}' for reference", r.asset_id));
        }
        self.references.insert(r);
        Ok(())
    }

    pub fn remove_reference(&mut self, r: &MediaReference) -> bool {
        self.references.remove(r)
    }

    /// Delete an asset only when no `MediaReference` remains.
    pub fn remove_asset_if_unreferenced(&mut self, asset_id: &str) -> bool {
        if self.references.iter().any(|r| r.asset_id == asset_id) {
            return false;
        }
        self.assets.remove(asset_id).is_some()
    }

    /// Collect and return unreferenced blobs (those with zero referencing assets).
    pub fn gc_unreferenced_blobs(&mut self) -> Vec<MediaBlob> {
        let live_blobs: HashSet<&str> = self.assets.values().map(|a| a.blob_id.as_str()).collect();
        let dead_keys: Vec<String> = self
            .blobs
            .keys()
            .filter(|k| !live_blobs.contains(k.as_str()))
            .cloned()
            .collect();
        let mut freed = Vec::with_capacity(dead_keys.len());
        for k in dead_keys {
            if let Some(blob) = self.blobs.remove(&k) {
                freed.push(blob);
            }
        }
        freed
    }

    pub fn blob_count(&self) -> usize {
        self.blobs.len()
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_import_shares_one_blob_and_gc_respects_references() {
        let mut reg = ThreeLevelMediaRegistry::new();
        reg.register_blob(MediaBlob {
            content_hash: "sha256-abc".into(),
            physical_path: PathBuf::from("/blobs/abc.mp4"),
            byte_length: 1024,
        });
        reg.register_asset(MediaAssetEntry {
            asset_id: "asset-1".into(),
            blob_id: "sha256-abc".into(),
            duration_ms: Some(5000),
            provenance: "import-a".into(),
            source_asset_id: None,
            derivation_type: DerivationType::Original,
        })
        .unwrap();
        reg.register_asset(MediaAssetEntry {
            asset_id: "asset-2".into(),
            blob_id: "sha256-abc".into(),
            duration_ms: Some(5000),
            provenance: "import-b".into(),
            source_asset_id: None,
            derivation_type: DerivationType::Original,
        })
        .unwrap();
        assert_eq!(reg.blob_count(), 1);
        assert_eq!(reg.asset_count(), 2);

        let r1 = MediaReference {
            project_id: "p1".into(),
            asset_id: "asset-1".into(),
            owner_type: OwnerType::Clip,
            owner_id: "c1".into(),
        };
        reg.add_reference(r1.clone()).unwrap();
        // Referenced asset cannot be removed
        assert!(!reg.remove_asset_if_unreferenced("asset-1"));
        // Unreferenced asset-2 can be removed, but blob stays because asset-1 still uses it
        assert!(reg.remove_asset_if_unreferenced("asset-2"));
        assert!(reg.gc_unreferenced_blobs().is_empty());
        assert_eq!(reg.blob_count(), 1);

        // Remove reference -> asset-1 removed -> GC frees blob
        assert!(reg.remove_reference(&r1));
        assert!(reg.remove_asset_if_unreferenced("asset-1"));
        let freed = reg.gc_unreferenced_blobs();
        assert_eq!(freed.len(), 1);
        assert_eq!(freed[0].content_hash, "sha256-abc");
        assert_eq!(reg.blob_count(), 0);
    }

    #[test]
    fn leased_blob_store_protects_active_readers_and_recovers_all_crash_states() {
        let tmp = std::env::temp_dir().join(format!("octavius-e2-gc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let markers_dir = tmp.join("markers");
        let quarantine_dir = tmp.join("quarantine");
        let store = LeasedBlobStore::new(markers_dir.clone(), quarantine_dir.clone()).unwrap();

        let live_path = tmp.join("blob-1.bin");
        std::fs::write(&live_path, b"hello-media").unwrap();
        let hash = fnv1a_hex(b"hello-media");

        store.register_blob_generation(&hash, &live_path).unwrap();
        // Acquire lease -> GC must NOT touch leased blob even with 0 references
        let lease = store.acquire_lease(&hash).unwrap();
        assert_eq!(store.collect_garbage_with_markers(fnv1a_hex).unwrap().reclaimed, 0);
        assert!(live_path.exists());
        drop(lease);

        // Now 0 refs, 0 leases -> GC quarantines and deletes
        let report = store.collect_garbage_with_markers(fnv1a_hex).unwrap();
        assert_eq!(report.reclaimed, 1);
        assert!(!live_path.exists());
        assert_eq!(store.state_of(&hash), Some(BlobLifecycleState::Gone));

        // Crash recovery: marker + quarantined intact file + live reference -> restores Live
        let live2 = tmp.join("blob-2.bin");
        let quar2 = quarantine_dir.join("blob-2.q");
        std::fs::write(&quar2, b"recover-me").unwrap();
        let hash2 = fnv1a_hex(b"recover-me");
        store.add_reference_for_test(&hash2, "proj-a");
        store.write_marker_for_test(&DurableReclaimMarker {
            generation: 1,
            content_hash: hash2.clone(),
            live_path: live2.clone(),
            quarantine_path: quar2.clone(),
            state: ReclaimMarkerState::Quarantined,
        }).unwrap();
        store.reconcile_startup(fnv1a_hex).unwrap();
        assert!(live2.exists());
        assert_eq!(store.state_of(&hash2), Some(BlobLifecycleState::Live));

        // Crash recovery: marker + corrupted live file + live reference -> RepairRequired (never served)
        std::fs::write(&live2, b"corrupted!").unwrap();
        store.write_marker_for_test(&DurableReclaimMarker {
            generation: 2,
            content_hash: hash2.clone(),
            live_path: live2.clone(),
            quarantine_path: quar2.clone(),
            state: ReclaimMarkerState::Deleting,
        }).unwrap();
        store.reconcile_startup(fnv1a_hex).unwrap();
        assert_eq!(store.state_of(&hash2), Some(BlobLifecycleState::RepairRequired));
        assert!(store.acquire_lease(&hash2).is_err());

        // Re-import identical content repairs RepairRequired -> Live
        std::fs::write(&live2, b"recover-me").unwrap();
        store.register_blob_generation(&hash2, &live2).unwrap();
        assert_eq!(store.state_of(&hash2), Some(BlobLifecycleState::Live));
        assert!(store.acquire_lease(&hash2).is_ok());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlobLifecycleState {
    Live,
    Reclaiming,
    Gone,
    RepairRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReclaimMarkerState {
    Deleting,
    Quarantined,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DurableReclaimMarker {
    pub generation: u64,
    pub content_hash: String,
    pub live_path: PathBuf,
    pub quarantine_path: PathBuf,
    pub state: ReclaimMarkerState,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GcReport {
    pub reclaimed: usize,
    pub skipped_leased: usize,
    pub repair_required: usize,
}

struct BlobSlot {
    generation: u64,
    live_path: PathBuf,
    state: BlobLifecycleState,
    leases: usize,
    refs: HashSet<String>,
}

struct LeasedBlobInner {
    blobs: HashMap<String, BlobSlot>,
    next_gen: u64,
}

pub struct AssetLease {
    content_hash: String,
    generation: u64,
    inner: std::sync::Arc<std::sync::Mutex<LeasedBlobInner>>,
}

impl AssetLease {
    pub fn content_hash(&self) -> &str {
        &self.content_hash
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

impl Drop for AssetLease {
    fn drop(&mut self) {
        if let Ok(mut g) = self.inner.lock() {
            if let Some(slot) = g.blobs.get_mut(&self.content_hash) {
                if slot.generation == self.generation {
                    slot.leases = slot.leases.saturating_sub(1);
                }
            }
        }
    }
}

/// Atomic reference + RAII lease + durable GC marker store (`W-E2`).
pub struct LeasedBlobStore {
    markers_dir: PathBuf,
    quarantine_dir: PathBuf,
    inner: std::sync::Arc<std::sync::Mutex<LeasedBlobInner>>,
}

impl LeasedBlobStore {
    pub fn new(markers_dir: PathBuf, quarantine_dir: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(&markers_dir)?;
        std::fs::create_dir_all(&quarantine_dir)?;
        Ok(Self {
            markers_dir,
            quarantine_dir,
            inner: std::sync::Arc::new(std::sync::Mutex::new(LeasedBlobInner {
                blobs: HashMap::new(),
                next_gen: 1,
            })),
        })
    }

    pub fn state_of(&self, content_hash: &str) -> Option<BlobLifecycleState> {
        self.inner.lock().ok()?.blobs.get(content_hash).map(|s| s.state)
    }

    pub fn register_blob_generation(&self, content_hash: &str, live_path: &std::path::Path) -> Result<u64, String> {
        let mut g = self.inner.lock().map_err(|_| "lock poisoned".to_string())?;
        if let Some(existing) = g.blobs.get(content_hash) {
            if existing.state == BlobLifecycleState::Reclaiming {
                return Err("retryable: blob is currently Reclaiming".into());
            }
        }
        let gen_id = g.next_gen;
        g.next_gen += 1;
        let refs = g.blobs.get(content_hash).map(|s| s.refs.clone()).unwrap_or_default();
        g.blobs.insert(
            content_hash.to_string(),
            BlobSlot {
                generation: gen_id,
                live_path: live_path.to_path_buf(),
                state: BlobLifecycleState::Live,
                leases: 0,
                refs,
            },
        );
        Ok(gen_id)
    }

    pub fn add_reference(&self, content_hash: &str, project_id: &str) -> Result<(), String> {
        let mut g = self.inner.lock().map_err(|_| "lock poisoned".to_string())?;
        let slot = g.blobs.get_mut(content_hash).ok_or_else(|| "missing blob".to_string())?;
        if slot.state == BlobLifecycleState::Reclaiming {
            return Err("retryable: blob is Reclaiming".into());
        }
        slot.refs.insert(project_id.to_string());
        Ok(())
    }

    pub fn remove_reference(&self, content_hash: &str, project_id: &str) {
        if let Ok(mut g) = self.inner.lock() {
            if let Some(slot) = g.blobs.get_mut(content_hash) {
                slot.refs.remove(project_id);
            }
        }
    }

    pub fn acquire_lease(&self, content_hash: &str) -> Result<AssetLease, String> {
        let mut g = self.inner.lock().map_err(|_| "lock poisoned".to_string())?;
        let slot = g.blobs.get_mut(content_hash).ok_or_else(|| "missing blob".to_string())?;
        if slot.state != BlobLifecycleState::Live {
            return Err(format!("cannot acquire lease in state {:?}", slot.state));
        }
        slot.leases += 1;
        let generation = slot.generation;
        Ok(AssetLease {
            content_hash: content_hash.to_string(),
            generation,
            inner: self.inner.clone(),
        })
    }

    fn marker_path(&self, content_hash: &str) -> PathBuf {
        self.markers_dir.join(format!("{content_hash}.gc.json"))
    }

    fn write_marker_durable(&self, marker: &DurableReclaimMarker) -> std::io::Result<()> {
        let path = self.marker_path(&marker.content_hash);
        let tmp = self.markers_dir.join(format!("{}.gc.tmp", marker.content_hash));
        let bytes = serde_json::to_vec(marker).map_err(std::io::Error::other)?;
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn collect_garbage_with_markers(&self, _hash_fn: fn(&[u8]) -> String) -> std::io::Result<GcReport> {
        let mut candidates = Vec::new();
        let mut skipped_leased = 0usize;
        {
            let mut g = self.inner.lock().unwrap();
            for (hash, slot) in g.blobs.iter_mut() {
                if slot.state == BlobLifecycleState::Live && slot.refs.is_empty() {
                    if slot.leases > 0 {
                        skipped_leased += 1;
                        continue;
                    }
                    slot.state = BlobLifecycleState::Reclaiming;
                    let q = self.quarantine_dir.join(format!("{hash}-{}.quarantine", slot.generation));
                    candidates.push(DurableReclaimMarker {
                        generation: slot.generation,
                        content_hash: hash.clone(),
                        live_path: slot.live_path.clone(),
                        quarantine_path: q,
                        state: ReclaimMarkerState::Quarantined,
                    });
                }
            }
        }

        let mut reclaimed = 0usize;
        for marker in candidates {
            self.write_marker_durable(&marker)?;
            if marker.live_path.exists() {
                let _ = std::fs::rename(&marker.live_path, &marker.quarantine_path);
            }
            if marker.quarantine_path.exists() {
                std::fs::remove_file(&marker.quarantine_path)?;
            }
            let _ = std::fs::remove_file(self.marker_path(&marker.content_hash));
            if let Ok(mut g) = self.inner.lock() {
                if let Some(slot) = g.blobs.get_mut(&marker.content_hash) {
                    slot.state = BlobLifecycleState::Gone;
                }
            }
            reclaimed += 1;
        }

        Ok(GcReport {
            reclaimed,
            skipped_leased,
            repair_required: 0,
        })
    }

    pub fn reconcile_startup(&self, hash_fn: fn(&[u8]) -> String) -> std::io::Result<()> {
        let entries = std::fs::read_dir(&self.markers_dir)?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let bytes = std::fs::read(&path)?;
            let marker: DurableReclaimMarker = serde_json::from_slice(&bytes).map_err(std::io::Error::other)?;
            let mut g = self.inner.lock().unwrap();
            let has_refs = g
                .blobs
                .get(&marker.content_hash)
                .is_some_and(|s| !s.refs.is_empty());
            let quar_exists = marker.quarantine_path.exists();
            let live_exists = marker.live_path.exists();

            let next_state = if quar_exists && !has_refs {
                let _ = std::fs::remove_file(&marker.quarantine_path);
                let _ = std::fs::remove_file(&path);
                BlobLifecycleState::Gone
            } else if quar_exists && has_refs {
                let data = std::fs::read(&marker.quarantine_path)?;
                if hash_fn(&data) == marker.content_hash {
                    std::fs::rename(&marker.quarantine_path, &marker.live_path)?;
                    let _ = std::fs::remove_file(&path);
                    BlobLifecycleState::Live
                } else {
                    BlobLifecycleState::RepairRequired
                }
            } else if live_exists && has_refs {
                let data = std::fs::read(&marker.live_path)?;
                if hash_fn(&data) == marker.content_hash {
                    let _ = std::fs::remove_file(&path);
                    BlobLifecycleState::Live
                } else {
                    BlobLifecycleState::RepairRequired
                }
            } else if live_exists && !has_refs {
                let _ = std::fs::remove_file(&marker.live_path);
                let _ = std::fs::remove_file(&path);
                BlobLifecycleState::Gone
            } else if has_refs {
                BlobLifecycleState::RepairRequired
            } else {
                let _ = std::fs::remove_file(&path);
                BlobLifecycleState::Gone
            };

            let slot = g.blobs.entry(marker.content_hash.clone()).or_insert(BlobSlot {
                generation: marker.generation,
                live_path: marker.live_path.clone(),
                state: next_state,
                leases: 0,
                refs: HashSet::new(),
            });
            slot.state = next_state;
        }
        Ok(())
    }

    #[cfg(test)]
    fn add_reference_for_test(&self, content_hash: &str, project_id: &str) {
        let mut g = self.inner.lock().unwrap();
        let slot = g.blobs.entry(content_hash.to_string()).or_insert(BlobSlot {
            generation: 1,
            live_path: PathBuf::new(),
            state: BlobLifecycleState::Reclaiming,
            leases: 0,
            refs: HashSet::new(),
        });
        slot.refs.insert(project_id.to_string());
    }

    #[cfg(test)]
    fn write_marker_for_test(&self, marker: &DurableReclaimMarker) -> std::io::Result<()> {
        self.write_marker_durable(marker)
    }
}

#[cfg(test)]
fn fnv1a_hex(data: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
