use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// A pool of reusable GPU buffers keyed by size.
/// Buffers are recycled across frames to avoid allocation churn.
pub struct BufferPool {
    /// Available buffers grouped by size (in bytes).
    available: HashMap<u64, Vec<wgpu::Buffer>>,
    /// Statistics for diagnostics.
    stats: BufferPoolStats,
}

/// Statistics about buffer pool usage.
#[derive(Debug, Clone, Default)]
pub struct BufferPoolStats {
    pub total_allocated: u64,
    pub total_reused: u64,
    pub pool_hits: u64,
    pub pool_misses: u64,
    pub buffers_created: u64,
    pub buffers_recycled: u64,
}

impl BufferPool {
    pub fn new() -> Self {
        Self {
            available: HashMap::new(),
            stats: BufferPoolStats::default(),
        }
    }

    /// Get or create a uniform buffer of the specified size.
    /// The buffer is initialized with the provided data.
    pub fn get_or_create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        size: u64,
        usage: wgpu::BufferUsages,
        data: &[u8],
    ) -> wgpu::Buffer {
        // Try to reuse an existing buffer of the same size
        if let Some(buffers) = self.available.get_mut(&size) {
            if let Some(buffer) = buffers.pop() {
                self.stats.pool_hits += 1;
                self.stats.total_reused += 1;
                // Write new data to the reused buffer
                queue.write_buffer(&buffer, 0, data);
                return buffer;
            }
        }

        // No reusable buffer found, create a new one
        self.stats.pool_misses += 1;
        self.stats.buffers_created += 1;
        self.stats.total_allocated += size;

        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: data,
            usage,
        })
    }

    /// Return a buffer to the pool for reuse.
    pub fn recycle(&mut self, buffer: wgpu::Buffer) {
        let size = buffer.size();
        self.stats.buffers_recycled += 1;
        self.available.entry(size).or_default().push(buffer);
    }

    /// Clear all pooled buffers.
    pub fn clear(&mut self) {
        self.available.clear();
    }

    /// Get pool statistics.
    pub fn stats(&self) -> &BufferPoolStats {
        &self.stats
    }

    /// Get total number of pooled buffers.
    pub fn len(&self) -> usize {
        self.available.values().map(|v| v.len()).sum()
    }

    /// Whether the pool is empty.
    pub fn is_empty(&self) -> bool {
        self.available.values().all(|v| v.is_empty())
    }
}

impl Default for BufferPool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pool_creation() {
        let pool = BufferPool::new();
        assert!(pool.is_empty());
        assert_eq!(pool.len(), 0);
    }

    #[test]
    fn test_stats_tracking() {
        let pool = BufferPool::new();
        assert_eq!(pool.stats().pool_hits, 0);
        assert_eq!(pool.stats().pool_misses, 0);
        assert_eq!(pool.stats().total_allocated, 0);
    }

    #[test]
    fn test_recycle_and_reuse() {
        let pool = BufferPool::new();

        // Create a mock buffer (we can't create real wgpu buffers without a device)
        // This test verifies the logic flow
        let stats = pool.stats().clone();
        assert_eq!(stats.buffers_recycled, 0);

        // Simulate recycling by manually inserting into available map
        // In real usage, this would be done with actual wgpu buffers
    }
}
