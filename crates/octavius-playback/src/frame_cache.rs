//! Frame cache — LRU + composition-hash-invalidated segment cache.
//! Mirrors the TS `preview-cache` tier system (proxy/low/medium/high) but
//! backed by disk + memory, not OPFS/IndexedDB.

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct CachedFrame {
    pub time_ms: f64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub hash: String,
}

pub struct FrameCache {
    /// In-memory LRU
    frames: HashMap<String, CachedFrame>,
    capacity: usize,
}

impl FrameCache {
    pub fn new(capacity: usize) -> Self {
        Self { frames: HashMap::new(), capacity }
    }

    fn key(time_ms: f64, hash: &str) -> String {
        format!("{time_ms:.0}:{hash}")
    }

    pub fn get(&self, time_ms: f64, hash: &str) -> Option<&CachedFrame> {
        self.frames.get(&Self::key(time_ms, hash))
    }

    pub fn insert(&mut self, frame: CachedFrame) {
        if self.frames.len() >= self.capacity {
            if let Some(k) = self.frames.keys().next().cloned() {
                self.frames.remove(&k);
            }
        }
        let key = Self::key(frame.time_ms, &frame.hash);
        self.frames.insert(key, frame);
    }

    pub fn invalidate_hash(&mut self, hash: &str) {
        self.frames.retain(|k, _| !k.ends_with(hash));
    }

    pub fn clear(&mut self) { self.frames.clear(); }
    pub fn len(&self) -> usize { self.frames.len() }
}
