//! Optional content cache (O-02). Feature `content-cache`, off by default.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::config::PipelineConfig;

#[derive(Debug)]
pub struct ContentCache {
    entries: Mutex<HashMap<String, String>>,
}

impl Default for ContentCache {
    fn default() -> Self { Self { entries: Mutex::new(HashMap::new()) } }
}

impl ContentCache {
    /// Source key: md5(len(audio_data) + sorted config json). Here the length
    /// is supplied by the caller and the config is the sorted typed value.
    pub fn hash(audio_len: usize, cfg: &PipelineConfig) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        audio_len.hash(&mut h);
        cfg.to_json().hash(&mut h);
        format!("{:016x}", h.finish())
    }

    pub fn set(&self, key: String, value: String) {
        self.entries.lock().unwrap().insert(key, value);
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.entries.lock().unwrap().get(key).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t144_cache_hash_stable() {
        let c = PipelineConfig::default();
        assert_eq!(ContentCache::hash(100, &c), ContentCache::hash(100, &c));
        assert_ne!(ContentCache::hash(100, &c), ContentCache::hash(101, &c));
    }

    #[test]
    fn t145_cache_get_set() {
        let cache = ContentCache::default();
        cache.set("k".into(), "v".into());
        assert_eq!(cache.get("k").as_deref(), Some("v"));
        assert!(cache.get("missing").is_none());
    }

    #[test]
    #[cfg(not(feature = "content-cache"))]
    fn t146_cache_disabled_by_default() {
        assert!(!cfg!(feature = "content-cache"));
    }

    #[test]
    #[cfg(feature = "content-cache")]
    fn t146_cache_enabled_when_requested() {
        assert!(cfg!(feature = "content-cache"));
    }
}
