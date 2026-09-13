use std::collections::{HashMap, VecDeque};

use anyhow::Result;
use wgpu::TextureFormat;

/// Cache key: (source_id, frame_index) where frame_index is deterministic.
pub type CacheKey = (String, u64);

/// Default maximum number of textures to keep in cache.
const DEFAULT_MAX_TEXTURES: usize = 64;

/// Manages GPU textures for decoded video frames.
/// Uses deterministic integer frame indices, never floating-point timestamps.
/// Implements LRU eviction when the cache exceeds max_size.
pub struct TextureCache {
    textures: HashMap<CacheKey, wgpu::Texture>,
    /// Access order for LRU eviction: back = most recently used.
    access_order: VecDeque<CacheKey>,
    format: wgpu::TextureFormat,
    /// Maximum number of textures to keep. When exceeded, least recently used textures are evicted.
    max_size: usize,
}

impl TextureCache {
    pub fn new() -> Self {
        Self::with_max_size(DEFAULT_MAX_TEXTURES)
    }

    /// Create a texture cache with a custom maximum size.
    pub fn with_max_size(max_size: usize) -> Self {
        Self {
            textures: HashMap::new(),
            access_order: VecDeque::new(),
            format: TextureFormat::Rgba8UnormSrgb,
            max_size,
        }
    }

    /// Evict the least recently used texture when cache is full.
    fn evict_lru(&mut self) {
        while self.access_order.len() > self.max_size {
            if let Some(oldest_key) = self.access_order.pop_front() {
                self.textures.remove(&oldest_key);
            } else {
                break;
            }
        }
    }

    /// Mark a key as most recently used.
    fn touch(&mut self, key: &CacheKey) {
        // Remove from current position
        self.access_order.retain(|k| k != key);
        // Push to back (most recent)
        self.access_order.push_back(key.clone());
    }

    /// Upload RGBA CPU pixels to a GPU texture, or retrieve a cached texture.
    ///
    /// `key`: (source_id, frame_index) where frame_index is the deterministic seek target.
    /// `queue`: the wgpu Queue for writing texture data.
    /// `rgba`: raw RGBA8888 pixel data.
    /// `width`, `height`: texture dimensions in pixels.
    ///
    /// Returns a texture view suitable for binding as a shader input.
    pub fn upload_or_get(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: &CacheKey,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<wgpu::TextureView> {
        // Check if texture is cached
        let is_cached = self.textures.contains_key(key);

        // Return cached texture if available and mark as recently used
        if is_cached {
            self.touch(key);
            let texture = self.textures.get(key).unwrap();
            return Ok(texture.create_view(&wgpu::TextureViewDescriptor::default()));
        }

        // Evict LRU textures before adding new one
        self.evict_lru();

        let texture_size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("frame_{}_{}", key.0, key.1)),
            size: texture_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[self.format],
        });

        // Write pixel data via queue
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            texture_size,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.textures.insert(key.clone(), texture);
        self.access_order.push_back(key.clone());
        Ok(view)
    }

    /// Remove all cached textures.
    pub fn clear(&mut self) {
        self.textures.clear();
        self.access_order.clear();
    }

    /// Number of cached textures.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }

    /// Maximum number of textures the cache can hold.
    pub fn max_size(&self) -> usize {
        self.max_size
    }

    /// Set the maximum cache size. Evicts LRU textures if current size exceeds new max.
    pub fn set_max_size(&mut self, max_size: usize) {
        self.max_size = max_size;
        self.evict_lru();
    }

    /// Get cache hit/miss statistics (access order length indicates total accesses).
    pub fn stats(&self) -> TextureCacheStats {
        TextureCacheStats {
            cached: self.textures.len(),
            max_size: self.max_size,
            format: self.format,
        }
    }

    /// Get texture format.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }
}

/// Statistics about the texture cache.
#[derive(Debug, Clone)]
pub struct TextureCacheStats {
    pub cached: usize,
    pub max_size: usize,
    pub format: wgpu::TextureFormat,
}

impl Default for TextureCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_creation() {
        let cache = TextureCache::new();
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
        assert_eq!(cache.max_size(), DEFAULT_MAX_TEXTURES);
    }

    #[test]
    fn test_custom_max_size() {
        let cache = TextureCache::with_max_size(10);
        assert_eq!(cache.max_size(), 10);
    }

    #[test]
    fn test_set_max_size() {
        let mut cache = TextureCache::with_max_size(10);
        cache.set_max_size(5);
        assert_eq!(cache.max_size(), 5);
    }

    #[test]
    fn test_clear() {
        let mut cache = TextureCache::with_max_size(10);
        // Manually insert some entries to test clear
        cache.access_order.push_back(("src".to_string(), 0));
        cache.access_order.push_back(("src".to_string(), 1));
        cache.clear();
        assert!(cache.is_empty());
        assert!(cache.access_order.is_empty());
    }

    #[test]
    fn test_touch_moves_to_back() {
        let mut cache = TextureCache::with_max_size(10);
        let key0 = ("src".to_string(), 0);
        let key1 = ("src".to_string(), 1);
        let key2 = ("src".to_string(), 2);

        // Simulate adding to access order
        cache.access_order.push_back(key0.clone());
        cache.access_order.push_back(key1.clone());
        cache.access_order.push_back(key2.clone());

        // Touch key0 - should move it to back
        cache.touch(&key0);

        assert_eq!(cache.access_order.len(), 3);
        assert_eq!(cache.access_order[0], key1);
        assert_eq!(cache.access_order[1], key2);
        assert_eq!(cache.access_order[2], key0);
    }

    #[test]
    fn test_evict_lru_when_full() {
        let mut cache = TextureCache::with_max_size(3);

        // Add 3 items to access_order (simulates cache full)
        for i in 0..3 {
            cache.access_order.push_back(("src".to_string(), i));
        }

        assert_eq!(cache.access_order.len(), 3);

        // Add a 4th - should evict oldest via evict_lru
        cache.access_order.push_back(("src".to_string(), 3));
        cache.evict_lru();

        assert_eq!(cache.access_order.len(), 3);
        // Key 0 should be evicted (first in)
        assert!(!cache.access_order.contains(&("src".to_string(), 0)));
        assert!(cache.access_order.contains(&("src".to_string(), 3)));
    }

    #[test]
    fn test_stats() {
        let cache = TextureCache::with_max_size(64);
        let stats = cache.stats();
        assert_eq!(stats.cached, 0);
        assert_eq!(stats.max_size, 64);
    }
}
