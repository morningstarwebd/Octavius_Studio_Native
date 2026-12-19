use crate::{FrameProvider, VideoFrame};
use anyhow::Result;
use ner_color::source::DecodedColorMetadata;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// A prefetch buffer that decodes frames in the background.
/// This helps hide ffmpeg decode latency by pre-decoding upcoming frames.
pub struct PrefetchBuffer {
    /// The frame provider to prefetch from.
    provider: Arc<dyn FrameProvider>,
    /// Prefetched frames stored in a VecDeque (front = oldest, back = newest).
    buffer: Arc<Mutex<VecDeque<VideoFrame>>>,
    /// Maximum number of frames to prefetch ahead.
    prefetch_size: usize,
    /// Current prefetch position (next frame to decode).
    current_position: Arc<Mutex<f64>>,
    /// Frame duration in milliseconds.
    frame_duration_ms: f64,
    /// Whether prefetching is enabled.
    enabled: bool,
}

impl PrefetchBuffer {
    /// Create a new prefetch buffer.
    pub fn new(provider: Arc<dyn FrameProvider>, prefetch_size: usize) -> Self {
        let fps = provider.fps();
        let frame_duration_ms = if fps > 0.0 { 1000.0 / fps } else { 33.333 };

        Self {
            provider,
            buffer: Arc::new(Mutex::new(VecDeque::with_capacity(prefetch_size))),
            prefetch_size,
            current_position: Arc::new(Mutex::new(0.0)),
            frame_duration_ms,
            enabled: true,
        }
    }

    /// Start prefetching from a given time position.
    pub fn start_prefetch(&self, start_time_ms: f64) {
        if !self.enabled {
            return;
        }

        {
            let mut pos = self.current_position.lock().unwrap();
            *pos = start_time_ms;
        }

        let provider = self.provider.clone();
        let buffer = self.buffer.clone();
        let prefetch_size = self.prefetch_size;
        let frame_duration = self.frame_duration_ms;
        let current_position = self.current_position.clone();

        // Spawn a background thread for prefetching
        thread::spawn(move || {
            for _ in 0..prefetch_size {
                let time_ms = {
                    let pos = current_position.lock().unwrap();
                    *pos
                };

                // Decode the frame
                match provider.get_frame(time_ms) {
                    Ok(frame) => {
                        let mut buf = buffer.lock().unwrap();
                        if buf.len() < prefetch_size {
                            buf.push_back(frame);
                        }
                    }
                    Err(e) => {
                        tracing::warn!(
                            "[PREFETCH] Failed to decode frame at {:.2}ms: {}",
                            time_ms,
                            e
                        );
                        break;
                    }
                }

                // Advance position
                {
                    let mut pos = current_position.lock().unwrap();
                    *pos += frame_duration;
                }

                // Small sleep to avoid spinning too fast
                thread::sleep(Duration::from_millis(1));
            }
        });
    }

    /// Get a prefetched frame if available.
    pub fn get_prefetched(&self, time_ms: f64) -> Option<VideoFrame> {
        let mut buffer = self.buffer.lock().unwrap();

        // Find the frame with the closest timestamp
        if let Some(idx) = buffer
            .iter()
            .position(|f| (f.pts_ms - time_ms).abs() < self.frame_duration_ms / 2.0)
        {
            let frame = buffer.remove(idx).unwrap();
            return Some(frame);
        }

        None
    }

    /// Get a frame, checking prefetch buffer first, then falling back to direct decode.
    pub fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
        // Try prefetch buffer first
        if let Some(frame) = self.get_prefetched(time_ms) {
            return Ok(frame);
        }

        // Fall back to direct decode
        self.provider.get_frame(time_ms)
    }

    /// Clear the prefetch buffer.
    pub fn clear(&self) {
        let mut buffer = self.buffer.lock().unwrap();
        buffer.clear();
    }

    /// Get the number of prefetched frames.
    pub fn len(&self) -> usize {
        let buffer = self.buffer.lock().unwrap();
        buffer.len()
    }

    /// Whether the prefetch buffer is empty.
    pub fn is_empty(&self) -> bool {
        let buffer = self.buffer.lock().unwrap();
        buffer.is_empty()
    }

    /// Enable or disable prefetching.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.clear();
        }
    }

    /// Check if prefetching is enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Thread-safe wrapper for PrefetchBuffer that implements FrameProvider.
pub struct PrefetchProvider {
    inner: PrefetchBuffer,
}

impl PrefetchProvider {
    pub fn new(provider: Arc<dyn FrameProvider>, prefetch_size: usize) -> Self {
        Self {
            inner: PrefetchBuffer::new(provider, prefetch_size),
        }
    }

    pub fn start_prefetch(&self, start_time_ms: f64) {
        self.inner.start_prefetch(start_time_ms);
    }
}

impl FrameProvider for PrefetchProvider {
    fn dimensions(&self) -> (u32, u32) {
        self.inner.provider.dimensions()
    }

    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
        self.inner.get_frame(time_ms)
    }

    fn duration_ms(&self) -> f64 {
        self.inner.provider.duration_ms()
    }

    fn fps(&self) -> f64 {
        self.inner.provider.fps()
    }

    fn decoded_color(&self) -> DecodedColorMetadata {
        self.inner.provider.decoded_color()
    }

    // WP1.1: canonical/precision contract delegates to the wrapped provider
    // so a prefetch wrapper can never silently downgrade precision or colour
    // (the same failure mode as the still wrapper). The buffer only
    // prefetches RGBA8 transport frames; canonical delivery stays the inner
    // provider's own qualified path.
    fn canonical_source_bits(&self) -> Option<u8> {
        self.inner.provider.canonical_source_bits()
    }

    fn get_canonical_frame(
        &self,
        time_ms: f64,
    ) -> Result<ner_color::frame::CanonicalFrame> {
        self.inner.provider.get_canonical_frame(time_ms)
    }

    fn try_get_canonical_frame_for(
        &self,
        consumer: &str,
        time_ms: f64,
    ) -> Result<crate::CanonicalFetch> {
        self.inner.provider.try_get_canonical_frame_for(consumer, time_ms)
    }

    fn set_still_decode_config(&self, config: crate::PreviewDecodeConfig) {
        self.inner.provider.set_still_decode_config(config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    struct MockProvider {
        width: u32,
        height: u32,
        fps: f64,
    }

    impl MockProvider {
        fn new() -> Self {
            Self {
                width: 1920,
                height: 1080,
                fps: 30.0,
            }
        }
    }

    impl FrameProvider for MockProvider {
        fn dimensions(&self) -> (u32, u32) {
            (self.width, self.height)
        }

        fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
            Ok(VideoFrame {
                width: self.width,
                height: self.height,
                data: vec![0; (self.width * self.height * 4) as usize],
                pts_ms: time_ms,
                synthetic: false,
            })
        }

        fn duration_ms(&self) -> f64 {
            10000.0
        }

        fn fps(&self) -> f64 {
            self.fps
        }
    }

    #[test]
    fn test_prefetch_buffer_creation() {
        let provider = Arc::new(MockProvider::new());
        let buffer = PrefetchBuffer::new(provider, 10);
        assert!(buffer.is_empty());
        assert!(buffer.is_enabled());
    }

    #[test]
    fn test_prefetch_provider_creation() {
        let provider = Arc::new(MockProvider::new());
        let prefetch = PrefetchProvider::new(provider, 10);
        assert!(prefetch.dimensions() == (1920, 1080));
    }
}
