use std::collections::HashMap;

/// Cache for transition parameters to avoid recomputation across frames.
/// Transition parameters (progress, direction, etc.) are often constant or
/// change slowly, so caching them can save computation.
pub struct TransitionCache {
    /// Map from transition ID to cached parameters.
    cache: HashMap<String, CachedTransitionParams>,
    /// Statistics for diagnostics.
    stats: TransitionCacheStats,
}

/// Cached transition parameters.
#[derive(Debug, Clone)]
pub struct CachedTransitionParams {
    /// The cached progress value.
    pub progress: f64,
    /// The cached kind (e.g., "ocx-cross-dissolve", "push-left").
    pub kind: String,
    /// The cached parameters map.
    pub params: HashMap<String, f64>,
    /// The frame index when this was cached.
    pub frame_idx: u64,
}

/// Statistics about transition cache usage.
#[derive(Debug, Clone, Default)]
pub struct TransitionCacheStats {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub entries_evicted: u64,
}

impl TransitionCache {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            stats: TransitionCacheStats::default(),
        }
    }

    /// Get cached transition parameters if available.
    pub fn get(&mut self, transition_id: &str, frame_idx: u64) -> Option<&CachedTransitionParams> {
        if let Some(cached) = self.cache.get(transition_id) {
            // Only return cache hit if frame is within 1 frame of cached frame
            // (transitions change slowly, but we don't want stale data)
            if (cached.frame_idx as i64 - frame_idx as i64).abs() <= 1 {
                self.stats.cache_hits += 1;
                return Some(cached);
            }
        }
        self.stats.cache_misses += 1;
        None
    }

    /// Cache transition parameters.
    pub fn cache(
        &mut self,
        transition_id: &str,
        progress: f64,
        kind: &str,
        params: &HashMap<String, f64>,
        frame_idx: u64,
    ) {
        self.cache.insert(
            transition_id.to_string(),
            CachedTransitionParams {
                progress,
                kind: kind.to_string(),
                params: params.clone(),
                frame_idx,
            },
        );
    }

    /// Clear the cache.
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    /// Get cache statistics.
    pub fn stats(&self) -> &TransitionCacheStats {
        &self.stats
    }

    /// Get number of cached entries.
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }

    /// Evict entries older than a given frame index.
    pub fn evict_old(&mut self, max_age_frames: u64, current_frame: u64) {
        self.cache.retain(|_, cached| {
            let age = current_frame.saturating_sub(cached.frame_idx);
            if age > max_age_frames {
                self.stats.entries_evicted += 1;
                false
            } else {
                true
            }
        });
    }
}

impl Default for TransitionCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_creation() {
        let cache = TransitionCache::new();
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn test_cache_and_retrieve() {
        let mut cache = TransitionCache::new();
        let mut params = HashMap::new();
        params.insert("direction".to_string(), 1.0);

        cache.cache("trans-1", 0.5, "ocx-cross-dissolve", &params, 100);

        let cached = cache.get("trans-1", 100);
        assert!(cached.is_some());
        let cached = cached.unwrap();
        assert_eq!(cached.progress, 0.5);
        assert_eq!(cached.kind, "ocx-cross-dissolve");
        assert_eq!(cached.params.get("direction"), Some(&1.0));
    }

    #[test]
    fn test_cache_miss_on_different_frame() {
        let mut cache = TransitionCache::new();
        let params = HashMap::new();
        cache.cache("trans-1", 0.5, "ocx-cross-dissolve", &params, 100);

        // Frame 102 is more than 1 frame away from 100
        let cached = cache.get("trans-1", 102);
        assert!(cached.is_none());
    }

    #[test]
    fn test_evict_old() {
        let mut cache = TransitionCache::new();
        let params = HashMap::new();

        cache.cache("trans-1", 0.5, "ocx-cross-dissolve", &params, 100);
        cache.cache("trans-2", 0.3, "push-left", &params, 200);

        cache.evict_old(50, 200);

        assert_eq!(cache.len(), 1);
        assert!(cache.get("trans-2", 200).is_some());
    }
}
