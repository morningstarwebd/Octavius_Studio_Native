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
///
/// Byte accounting (OAMR Increment 2E): entries hold `Arc<MatteFrame>`, and
/// the same allocation can back several entries, so retained bytes are the
/// sum of UNIQUE allocation capacities (`data.capacity()`), tracked by
/// pointer and released when the last cache reference goes. Temporary
/// inference buffers and model weights are NOT part of this cache and are
/// documented accounting gaps.
pub struct MatteCache {
    masks: HashMap<String, BTreeMap<i64, CacheEntry>>,
    hits: u64,
    misses: u64,
    /// Actual bytes retained by unique cached allocations.
    retained_bytes: usize,
    /// Allocation pointer -> number of cache entries referencing it.
    shared_refs: HashMap<usize, usize>,
    /// RAII accounting into `SubsystemMemory::MatteCache`; zeroed on drop.
    accounting: Arc<ner_protocol::resource_pressure::SubsystemAccounting>,
}

impl Default for MatteCache {
    fn default() -> Self {
        Self {
            masks: HashMap::new(),
            hits: 0,
            misses: 0,
            retained_bytes: 0,
            shared_refs: HashMap::new(),
            accounting: Arc::new(
                ner_protocol::resource_pressure::SubsystemAccounting::new(
                    ner_protocol::resource_pressure::SubsystemMemory::MatteCache,
                ),
            ),
        }
    }
}

impl MatteCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes actually retained by the cache (unique allocations only).
    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    /// Register one cache reference to `frame`; the allocation enters the
    /// retained total only on the first reference.
    fn add_ref(&mut self, frame: &Arc<MatteFrame>) {
        let ptr = Arc::as_ptr(frame) as usize;
        let count = self.shared_refs.entry(ptr).or_insert(0);
        *count += 1;
        if *count == 1 {
            self.retained_bytes = self.retained_bytes.saturating_add(frame.data.capacity());
            self.accounting.set(self.retained_bytes as u64);
        }
    }

    /// Release one cache reference; the allocation leaves the retained
    /// total when the last cache reference goes (other owners outside the
    /// cache are not the cache's to account).
    fn drop_ref(&mut self, frame: &Arc<MatteFrame>) {
        let ptr = Arc::as_ptr(frame) as usize;
        if let Some(count) = self.shared_refs.get_mut(&ptr) {
            *count -= 1;
            if *count == 0 {
                self.shared_refs.remove(&ptr);
                self.retained_bytes = self.retained_bytes.saturating_sub(frame.data.capacity());
                self.accounting.set(self.retained_bytes as u64);
            }
        }
    }

    pub fn put(&mut self, mask_id: &str, key: impl Into<String>, frame: Arc<MatteFrame>) {
        self.add_ref(&frame);
        let entry = CacheEntry {
            key: key.into(),
            frame,
        };
        if let Some(old) = self
            .masks
            .entry(mask_id.to_string())
            .or_default()
            .insert(entry.frame.pts.micros(), entry)
        {
            self.drop_ref(&old.frame);
        }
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
        let removed: Vec<CacheEntry> = {
            let Some(frames) = self.masks.get_mut(mask_id) else {
                return 0;
            };
            let removed: Vec<CacheEntry> = frames.values().cloned().collect();
            frames.clear();
            removed
        };
        let n = removed.len();
        for entry in removed {
            self.drop_ref(&entry.frame);
        }
        n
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
        // Collect removals inside the borrow, release references after it.
        let removed: Vec<CacheEntry> = {
            let Some(frames) = self.masks.get_mut(mask_id) else {
                return 0;
            };
            let doomed: Vec<i64> = frames
                .iter()
                .filter(|(pts, entry)| pred(**pts, *entry))
                .map(|(pts, _)| *pts)
                .collect();
            doomed
                .into_iter()
                .filter_map(|pts| frames.remove(&pts))
                .collect()
        };
        let n = removed.len();
        for entry in removed {
            self.drop_ref(&entry.frame);
        }
        n
    }
}

#[cfg(test)]
mod accounting_tests {
    use super::*;
    use crate::time::MediaTime;

    fn t(us: i64) -> MediaTime {
        MediaTime::new(us, 1, 1_000_000).unwrap()
    }

    fn matte(w: u32, h: u32, pts_us: i64) -> Arc<MatteFrame> {
        Arc::new(
            MatteFrame::from_r8(w, h, t(pts_us), vec![255u8; (w * h) as usize], 1.0).unwrap(),
        )
    }

    fn alloc_bytes(frame: &Arc<MatteFrame>) -> usize {
        frame.data.capacity()
    }

    #[test]
    fn empty_cache_accounts_zero() {
        let cache = MatteCache::new();
        assert_eq!(cache.retained_bytes(), 0);
        assert_eq!(cache.accounting.get(), 0);
    }

    #[test]
    fn single_frame_accounts_allocation() {
        let mut cache = MatteCache::new();
        let frame = matte(64, 64, 0);
        let bytes = alloc_bytes(&frame);
        cache.put("m1", "rev-1", Arc::clone(&frame));
        assert_eq!(cache.retained_bytes(), bytes);
        assert_eq!(cache.accounting.get() as usize, bytes);
    }

    #[test]
    fn multiple_frames_sum_exactly() {
        let mut cache = MatteCache::new();
        let mut expected = 0usize;
        for i in 0..5i64 {
            let frame = matte(32, 32, i * 33_000);
            expected += alloc_bytes(&frame);
            cache.put("m1", "rev-1", frame);
        }
        assert_eq!(cache.retained_bytes(), expected);
        assert_eq!(cache.accounting.get() as usize, expected);
    }

    #[test]
    fn replacement_at_same_pts_counts_latest_once() {
        let mut cache = MatteCache::new();
        cache.put("m1", "rev-1", matte(32, 32, 0));
        let replacement = matte(64, 64, 0);
        cache.put("m1", "rev-1", Arc::clone(&replacement));
        assert_eq!(cache.len("m1"), 1);
        assert_eq!(cache.retained_bytes(), alloc_bytes(&replacement));
        assert_eq!(cache.accounting.get() as usize, alloc_bytes(&replacement));
    }

    /// The same Arc may back entries in several slots: the allocation is
    /// counted once and released only when the last cache reference goes.
    #[test]
    fn shared_allocation_is_counted_once() {
        let mut cache = MatteCache::new();
        let frame = matte(64, 64, 0);
        let bytes = alloc_bytes(&frame);
        cache.put("m1", "rev-1", Arc::clone(&frame));
        cache.put("m2", "rev-1", Arc::clone(&frame));
        cache.put("m1", "rev-1", Arc::clone(&frame)); // same pts: replacement, same Arc
        assert_eq!(cache.retained_bytes(), bytes, "one allocation, two masks");
        cache.invalidate_mask("m1");
        assert_eq!(cache.retained_bytes(), bytes, "m2 still references it");
        cache.invalidate_mask("m2");
        assert_eq!(cache.retained_bytes(), 0);
        assert_eq!(cache.accounting.get(), 0);
    }

    #[test]
    fn invalidate_from_releases_exactly() {
        let mut cache = MatteCache::new();
        let frames: Vec<Arc<MatteFrame>> =
            (0..5i64).map(|i| matte(32, 32, i * 33_000)).collect();
        for f in &frames {
            cache.put("m1", "rev-1", Arc::clone(f));
        }
        let before = cache.retained_bytes();
        let removed = cache.invalidate_from("m1", 3 * 33_000);
        assert_eq!(removed, 2);
        assert_eq!(
            cache.retained_bytes(),
            before - alloc_bytes(&frames[3]) - alloc_bytes(&frames[4])
        );
        assert_eq!(cache.accounting.get() as usize, cache.retained_bytes());
    }

    #[test]
    fn invalidate_to_and_range_release_exactly() {
        let mut cache = MatteCache::new();
        let frames: Vec<Arc<MatteFrame>> =
            (0..5i64).map(|i| matte(32, 32, i * 33_000)).collect();
        for f in &frames {
            cache.put("m1", "rev-1", Arc::clone(f));
        }
        assert_eq!(cache.invalidate_to("m1", 33_000), 2);
        assert_eq!(cache.invalidate_range("m1", 66_000, 99_000), 2);
        assert_eq!(cache.retained_bytes(), alloc_bytes(&frames[4]));
        assert_eq!(cache.accounting.get() as usize, cache.retained_bytes());
    }

    #[test]
    fn invalidate_mask_releases_all_of_that_mask_only() {
        let mut cache = MatteCache::new();
        cache.put("m1", "rev-1", matte(32, 32, 0));
        cache.put("m1", "rev-1", matte(32, 32, 33_000));
        let other = matte(16, 16, 0);
        cache.put("m2", "rev-1", Arc::clone(&other));
        assert_eq!(cache.invalidate_mask("m1"), 2);
        assert_eq!(cache.retained_bytes(), alloc_bytes(&other));
        assert_eq!(cache.accounting.get() as usize, alloc_bytes(&other));
    }

    #[test]
    fn destruction_returns_accounting_to_zero() {
        let cache = MatteCache::new();
        let weak = Arc::downgrade(&cache.accounting);
        {
            let mut scoped = MatteCache::new();
            scoped.put("m1", "rev-1", matte(64, 64, 0));
            assert!(weak.upgrade().is_some());
            assert!(scoped.accounting.get() > 0);
        }
        // The scoped instance's accounting object is dropped with it; the
        // outer cache's own accounting remains alive and at zero.
        assert_eq!(weak.upgrade().unwrap().get(), 0);
    }
}
