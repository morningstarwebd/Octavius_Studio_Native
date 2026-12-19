use crate::types::*;

/// Cache for render graph optimization across frames.
/// Stores topological order and graph structure fingerprints to avoid recomputation.
pub struct RenderGraphCache {
    /// Cached topological order from previous frame.
    cached_topological_order: Option<Vec<String>>,
    /// Hash of the previous graph structure (node types + connections).
    previous_graph_hash: u64,
    /// Statistics for diagnostics.
    stats: RenderGraphCacheStats,
}

/// Statistics about render graph cache usage.
#[derive(Debug, Clone, Default)]
pub struct RenderGraphCacheStats {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub graphs_compared: u64,
    pub identical_graphs: u64,
}

impl RenderGraphCache {
    pub fn new() -> Self {
        Self {
            cached_topological_order: None,
            previous_graph_hash: 0,
            stats: RenderGraphCacheStats::default(),
        }
    }

    /// Compute a fingerprint hash of the render graph structure.
    /// This captures node types and connections but not parameter values,
    /// since parameters change every frame but the structure often stays the same.
    pub fn compute_graph_hash(graph: &RenderGraph) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();

        // Hash node types and connections (structure only, not values)
        for node in &graph.nodes {
            // Hash node type discriminant
            std::mem::discriminant(node).hash(&mut hasher);

            // Hash connections (ports)
            match node {
                RenderNode::Transform { input, .. } => {
                    input.node_id.hash(&mut hasher);
                }
                RenderNode::Crop { input, .. } => {
                    input.node_id.hash(&mut hasher);
                }
                RenderNode::EffectStack { input, .. } => {
                    input.node_id.hash(&mut hasher);
                }
                RenderNode::Transition {
                    input_a, input_b, ..
                } => {
                    input_a.node_id.hash(&mut hasher);
                    input_b.node_id.hash(&mut hasher);
                }
                RenderNode::Composite { layers, .. } => {
                    for layer in layers {
                        layer.input.node_id.hash(&mut hasher);
                    }
                }
                RenderNode::Adjustment { input, .. } => {
                    input.node_id.hash(&mut hasher);
                }
                RenderNode::MaskNode { input, .. } => {
                    input.node_id.hash(&mut hasher);
                }
                RenderNode::GlobalGrading { input, .. } => {
                    input.node_id.hash(&mut hasher);
                }
                RenderNode::Output { input, .. } => {
                    input.node_id.hash(&mut hasher);
                }
                _ => {}
            }
        }

        hasher.finish()
    }

    /// Check if the graph structure has changed since the last frame.
    /// Returns true if the structure is identical (can reuse topological order).
    pub fn check_structure(&mut self, graph: &RenderGraph) -> bool {
        self.stats.graphs_compared += 1;

        let current_hash = Self::compute_graph_hash(graph);

        if current_hash == self.previous_graph_hash {
            self.stats.identical_graphs += 1;
            true
        } else {
            self.previous_graph_hash = current_hash;
            false
        }
    }

    /// Get cached topological order if available and graph structure hasn't changed.
    pub fn get_cached_topological_order(&mut self, graph: &RenderGraph) -> Option<&[String]> {
        if self.check_structure(graph) {
            if let Some(ref order) = self.cached_topological_order {
                self.stats.cache_hits += 1;
                return Some(order);
            }
        }
        self.stats.cache_misses += 1;
        None
    }

    /// Cache the topological order for reuse in the next frame.
    /// Also primes the hash so the next `get_cached_topological_order` call succeeds
    /// without requiring a prior `check_structure` call.
    pub fn cache_topological_order(&mut self, order: Vec<String>, graph: &RenderGraph) {
        self.cached_topological_order = Some(order);
        self.previous_graph_hash = Self::compute_graph_hash(graph);
    }

    /// Invalidate the cache (call when graph structure changes).
    pub fn invalidate(&mut self) {
        self.cached_topological_order = None;
        self.previous_graph_hash = 0;
    }

    /// Get cache statistics.
    pub fn stats(&self) -> &RenderGraphCacheStats {
        &self.stats
    }

    /// Reset statistics.
    pub fn reset_stats(&mut self) {
        self.stats = RenderGraphCacheStats::default();
    }
}

impl Default for RenderGraphCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_graph(node_count: usize) -> RenderGraph {
        let mut nodes = Vec::new();
        for i in 0..node_count {
            nodes.push(RenderNode::SolidColor {
                node_id: format!("node_{}", i),
                color: [1.0, 0.0, 0.0, 1.0],
                width: 100.0,
                height: 100.0,
            });
        }
        // Add output node
        nodes.push(RenderNode::Output {
            node_id: "output".to_string(),
            input: Port::new("node_0"),
        });

        RenderGraph {
            nodes,
            output_node: "output".to_string(),
            frame_width: 100,
            frame_height: 100,
            background_color: [0.0, 0.0, 0.0, 1.0],
            working_format: WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
            color_space: ColorSpace::Srgb,
        }
    }

    #[test]
    fn test_cache_creation() {
        let cache = RenderGraphCache::new();
        assert!(cache.cached_topological_order.is_none());
        assert_eq!(cache.previous_graph_hash, 0);
    }

    #[test]
    fn test_graph_hash_deterministic() {
        let graph = make_test_graph(3);
        let hash1 = RenderGraphCache::compute_graph_hash(&graph);
        let hash2 = RenderGraphCache::compute_graph_hash(&graph);
        assert_eq!(hash1, hash2);
    }

    #[test]
    fn test_graph_hash_changes_with_structure() {
        let graph1 = make_test_graph(3);
        let graph2 = make_test_graph(5);
        let hash1 = RenderGraphCache::compute_graph_hash(&graph1);
        let hash2 = RenderGraphCache::compute_graph_hash(&graph2);
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_structure_check() {
        let mut cache = RenderGraphCache::new();
        let graph = make_test_graph(3);

        // First check should report change (previous was 0)
        assert!(!cache.check_structure(&graph));

        // Second check with same structure should report no change
        assert!(cache.check_structure(&graph));
    }

    #[test]
    fn test_cache_topological_order() {
        let mut cache = RenderGraphCache::new();
        let graph = make_test_graph(3);

        // Cache a topological order
        let order = vec![
            "node_0".to_string(),
            "node_1".to_string(),
            "output".to_string(),
        ];
        cache.cache_topological_order(order, &graph);

        // Should be able to retrieve it
        let cached = cache.get_cached_topological_order(&graph);
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().len(), 3);
    }

    #[test]
    fn test_invalidate() {
        let mut cache = RenderGraphCache::new();
        let graph = make_test_graph(3);
        let order = vec!["node_0".to_string()];
        cache.cache_topological_order(order, &graph);

        cache.invalidate();
        assert!(cache.cached_topological_order.is_none());
        assert_eq!(cache.previous_graph_hash, 0);
    }

    #[test]
    fn test_stats_tracking() {
        let mut cache = RenderGraphCache::new();
        let graph = make_test_graph(3);

        // First check is a miss
        cache.get_cached_topological_order(&graph);
        assert_eq!(cache.stats().cache_misses, 1);

        // Cache an order
        let order = vec!["node_0".to_string()];
        cache.cache_topological_order(order, &graph);

        // Second check should be a hit
        cache.get_cached_topological_order(&graph);
        assert_eq!(cache.stats().cache_hits, 1);
    }
}
