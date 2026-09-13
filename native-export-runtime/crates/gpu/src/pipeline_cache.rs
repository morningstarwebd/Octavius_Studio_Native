use std::collections::HashMap;
use std::sync::Arc;

/// Cached render pipeline with its bind group layout.
pub type PipelinePair = (wgpu::RenderPipeline, wgpu::BindGroupLayout);

/// Generic pipeline cache using a HashMap for O(1) lookup.
/// Generic over `V` so tests can use simple types without GPU context.
pub struct PipelineCache<V = PipelinePair> {
    entries: HashMap<String, Arc<V>>,
    stats: PipelineCacheStats,
}

/// Statistics about pipeline cache usage.
#[derive(Debug, Clone, Default)]
pub struct PipelineCacheStats {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub pipelines_created: u64,
}

impl<V> PipelineCache<V> {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            stats: PipelineCacheStats::default(),
        }
    }

    /// Get a cached entry or create it using the provided factory function.
    pub fn get_or_create<F>(&mut self, name: &str, factory: F) -> Arc<V>
    where
        F: FnOnce() -> V,
    {
        if let Some(entry) = self.entries.get(name) {
            self.stats.cache_hits += 1;
            return entry.clone();
        }

        self.stats.cache_misses += 1;
        self.stats.pipelines_created += 1;

        let entry = Arc::new(factory());
        self.entries.insert(name.to_string(), entry.clone());
        entry
    }

    /// Get a cached entry by name.
    pub fn get(&self, name: &str) -> Option<Arc<V>> {
        self.entries.get(name).cloned()
    }

    /// Check if an entry is cached.
    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// Clear all cached entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Get cache statistics.
    pub fn stats(&self) -> &PipelineCacheStats {
        &self.stats
    }

    /// Get number of cached entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<V> Default for PipelineCache<V> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_creation() {
        let cache = PipelineCache::<i32>::new();
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn test_get_or_create() {
        let mut cache = PipelineCache::<i32>::new();
        let mut factory_calls = 0u32;

        // First access should create (cache miss)
        let val = cache.get_or_create("a", || {
            factory_calls += 1;
            42
        });
        assert_eq!(*val, 42);
        assert_eq!(factory_calls, 1);

        // Second access should hit cache (factory not called)
        let val = cache.get_or_create("a", || {
            factory_calls += 1;
            99
        });
        assert_eq!(*val, 42);
        assert_eq!(factory_calls, 1);

        assert_eq!(cache.stats().cache_hits, 1);
        assert_eq!(cache.stats().cache_misses, 1);
        assert_eq!(cache.stats().pipelines_created, 1);
    }

    #[test]
    fn test_has_and_len() {
        let mut cache = PipelineCache::<i32>::new();
        assert!(!cache.has("a"));
        assert_eq!(cache.len(), 0);

        cache.get_or_create("a", || 1);
        assert!(cache.has("a"));
        assert_eq!(cache.len(), 1);

        cache.get_or_create("b", || 2);
        assert!(cache.has("b"));
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn test_clear() {
        let mut cache = PipelineCache::<i32>::new();
        cache.get_or_create("a", || 1);
        cache.get_or_create("b", || 2);
        assert_eq!(cache.len(), 2);

        cache.clear();
        assert!(cache.is_empty());
        assert!(!cache.has("a"));
        assert!(!cache.has("b"));
    }

    #[test]
    fn test_stats_default() {
        let cache = PipelineCache::<i32>::new();
        assert_eq!(cache.stats().cache_hits, 0);
        assert_eq!(cache.stats().cache_misses, 0);
        assert_eq!(cache.stats().pipelines_created, 0);
    }

    #[test]
    fn test_different_names_independent() {
        let mut cache = PipelineCache::<i32>::new();
        cache.get_or_create("x", || 10);
        cache.get_or_create("y", || 20);

        assert_eq!(*cache.get("x").unwrap(), 10);
        assert_eq!(*cache.get("y").unwrap(), 20);
    }
}
