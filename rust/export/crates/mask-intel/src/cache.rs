use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::matte::MatteFrame;

/// One cached frame plus the revision key it was produced under.
#[derive(Clone)]
pub struct CacheEntry {
    pub key: String,
    pub frame: Arc<MatteFrame>,
}

/// Deterministic cache key: any change to the mask, the model/runtime, the
/// tracking/refinement settings or the processing resolution yields a new key,
/// so stale entries can never be served.
pub fn cache_key(
    mask_id: &str,
    revision: u64,
    backend_id: &str,
    settings_tag: &str,
    width: u32,
    height: u32,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(mask_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(revision.to_le_bytes());
    hasher.update(b"\0");
    hasher.update(backend_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(settings_tag.as_bytes());
    hasher.update(b"\0");
    hasher.update(width.to_le_bytes());
    hasher.update(height.to_le_bytes());
    hex::encode(&hasher.finalize()[..16])
}

#[derive(Default, Debug, Clone, Copy)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub frames: usize,
}

/// In-memory, revision-keyed matte cache with selective invalidation.
///
/// A correction at frame 250 only needs `250..end` recomputed; frames before
/// the correction stay valid and must not be thrown away.
#[derive(Default)]
pub struct MatteCache {
    masks: HashMap<String, BTreeMap<i64, CacheEntry>>,
    hits: u64,
    misses: u64,
}

impl MatteCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put(&mut self, mask_id: &str, key: impl Into<String>, frame: Arc<MatteFrame>) {
        let entry = CacheEntry {
            key: key.into(),
            frame,
        };
        self.masks
            .entry(mask_id.to_string())
            .or_default()
            .insert(entry.frame.pts.micros(), entry);
    }

    /// Fetch only when the entry's revision key matches the requested one.
    pub fn get(
        &mut self,
        mask_id: &str,
        pts_micros: i64,
        expected_key: &str,
    ) -> Option<Arc<MatteFrame>> {
        let hit = self
            .masks
            .get(mask_id)
            .and_then(|frames| frames.get(&pts_micros))
            .filter(|entry| entry.key == expected_key)
            .map(|entry| Arc::clone(&entry.frame));
        if hit.is_some() {
            self.hits += 1;
        } else {
            self.misses += 1;
        }
        hit
    }

    /// Drop every cached frame at or after `from_micros` (forward propagation).
    pub fn invalidate_from(&mut self, mask_id: &str, from_micros: i64) -> usize {
        self.retain_invalid(mask_id, |pts, _| pts >= from_micros)
    }

    /// Drop every cached frame at or before `to_micros` (backward propagation).
    pub fn invalidate_to(&mut self, mask_id: &str, to_micros: i64) -> usize {
        self.retain_invalid(mask_id, |pts, _| pts <= to_micros)
    }

    /// Invalidate according to tracking dependency direction.
    pub fn invalidate_for_direction(
        &mut self,
        mask_id: &str,
        time_micros: i64,
        direction: crate::source::TrackDirection,
    ) -> usize {
        match direction {
            crate::source::TrackDirection::Forward => self.invalidate_from(mask_id, time_micros),
            crate::source::TrackDirection::Backward => self.invalidate_to(mask_id, time_micros),
            crate::source::TrackDirection::Bidirectional => self.invalidate_mask(mask_id),
        }
    }

    /// Drop cached frames in `[from_micros, to_micros]` so a bounded window
    /// can be recomputed without touching the rest of the clip.
    pub fn invalidate_range(&mut self, mask_id: &str, from_micros: i64, to_micros: i64) -> usize {
        if from_micros > to_micros {
            return 0;
        }
        self.retain_invalid(mask_id, |pts, _| pts >= from_micros && pts <= to_micros)
    }

    /// Drop every cached frame for one mask (backend/settings change).
    pub fn invalidate_mask(&mut self, mask_id: &str) -> usize {
        match self.masks.remove(mask_id) {
            Some(frames) => {
                let removed = frames.len();
                self.masks.insert(mask_id.to_string(), BTreeMap::new());
                removed
            }
            None => 0,
        }
    }

    /// Number of cached frames for a mask.
    pub fn len(&self, mask_id: &str) -> usize {
        self.masks.get(mask_id).map(BTreeMap::len).unwrap_or(0)
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits,
            misses: self.misses,
            frames: self.masks.values().map(BTreeMap::len).sum(),
        }
    }

    fn retain_invalid<F>(&mut self, mask_id: &str, pred: F) -> usize
    where
        F: Fn(i64, &CacheEntry) -> bool,
    {
        let Some(frames) = self.masks.get_mut(mask_id) else {
            return 0;
        };
        let before = frames.len();
        frames.retain(|pts, entry| !pred(*pts, entry));
        before - frames.len()
    }
}
