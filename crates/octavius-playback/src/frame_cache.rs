//! Rendered-frame cache — byte-budgeted LRU keyed by (session revision,
//! frame index). Replaces the TS IndexedDB/OPFS frame cache with an in-RAM
//! hot cache; the durable segment bake cache (disk) builds on this in M3+
//! with the same composition-hash invalidation semantics.

use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct CachedFrame {
    pub frame_index: u64,
    pub revision: u64,
    pub time_ms: f64,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
}

impl CachedFrame {
    pub fn bytes(&self) -> usize {
        self.rgba.len()
    }
}

struct Slot {
    frame: CachedFrame,
    last_use: u64,
}

pub struct FrameCache {
    frames: HashMap<(u64, u64), Slot>,
    capacity_bytes: usize,
    current_bytes: usize,
    clock: u64,
}

impl FrameCache {
    pub fn new(capacity_bytes: usize) -> Self {
        Self {
            frames: HashMap::new(),
            capacity_bytes: capacity_bytes.max(1024),
            current_bytes: 0,
            clock: 0,
        }
    }

    pub fn get(&mut self, revision: u64, frame_index: u64) -> Option<Arc<[u8]>> {
        self.clock += 1;
        let tick = self.clock;
        self.frames.get_mut(&(revision, frame_index)).map(|s| {
            s.last_use = tick;
            s.frame.rgba.clone()
        })
    }

    pub fn insert(&mut self, frame: CachedFrame) {
        self.clock += 1;
        let tick = self.clock;
        let key = (frame.revision, frame.frame_index);
        if let Some(old) = self.frames.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old.frame.bytes());
        }
        self.current_bytes += frame.bytes();
        self.frames.insert(key, Slot { frame, last_use: tick });
        self.evict_to_capacity();
    }

    /// Drop everything — used when the session changes wholesale.
    pub fn clear(&mut self) {
        self.frames.clear();
        self.current_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
    pub fn bytes(&self) -> usize {
        self.current_bytes
    }

    fn evict_to_capacity(&mut self) {
        if self.current_bytes <= self.capacity_bytes {
            return;
        }
        // LRU eviction by last_use tick.
        while self.current_bytes > self.capacity_bytes {
            let victim = self
                .frames
                .iter()
                .min_by_key(|(_, s)| s.last_use)
                .map(|(k, _)| *k);
            match victim {
                Some(k) => {
                    if let Some(s) = self.frames.remove(&k) {
                        self.current_bytes = self.current_bytes.saturating_sub(s.frame.bytes());
                    }
                }
                None => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(rev: u64, idx: u64) -> CachedFrame {
        CachedFrame {
            frame_index: idx,
            revision: rev,
            time_ms: idx as f64 * 33.3,
            width: 4,
            height: 4,
            rgba: Arc::from(vec![idx as u8; 64]),
        }
    }

    #[test]
    fn hit_and_miss() {
        let mut c = FrameCache::new(64 * 1024 * 1024);
        c.insert(frame(1, 10));
        assert!(c.get(1, 10).is_some());
        assert!(c.get(1, 11).is_none());
        // Different revision never shares frames (invalidation by construction).
        assert!(c.get(2, 10).is_none());
    }

    #[test]
    fn evicts_to_capacity_lru() {
        let mut c = FrameCache::new(64 * 16 + 32); // ~16 frames of 64 B
        for i in 0..20 {
            c.insert(frame(1, i));
        }
        assert!(c.bytes() <= c.capacity_bytes);
        // Oldest evicted, newest present.
        assert!(c.get(1, 0).is_none());
        assert!(c.get(1, 19).is_some());
    }
}
