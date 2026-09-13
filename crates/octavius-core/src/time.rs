//! Time math — port of `engine/time-scale.ts` and `engine/clip-time.ts`.

/// Converts between timeline ms, frames, and pixels.
#[derive(Debug, Clone)]
pub struct TimeScale {
    pub fps: f64,
    pub pixels_per_ms: f64,
}

impl TimeScale {
    pub fn new(fps: f64, pixels_per_ms: f64) -> Self { Self { fps, pixels_per_ms } }

    pub fn ms_to_frame(&self, ms: f64) -> i64 { (ms / 1000.0 * self.fps).round() as i64 }
    pub fn frame_to_ms(&self, frame: i64) -> f64 { frame as f64 / self.fps * 1000.0 }
    pub fn ms_to_px(&self, ms: f64) -> f64 { ms * self.pixels_per_ms }
    pub fn px_to_ms(&self, px: f64) -> f64 { px / self.pixels_per_ms }

    /// Zoom factor: multiply pixels_per_ms
    pub fn with_zoom(&self, zoom: f64) -> Self {
        Self { fps: self.fps, pixels_per_ms: self.pixels_per_ms * zoom }
    }
}

/// Clip-local time: `playhead_ms - clip.display.from`, clamped to >= 0.
/// Mirrors `getClipLocalTimeMs` in `engine/clip-time.ts`.
pub fn clip_local_time_ms(playhead_ms: f64, clip_display_from: f64) -> f64 {
    (playhead_ms - clip_display_from).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_scale_roundtrip() {
        let ts = TimeScale::new(30.0, 0.1);
        let ms = 1000.0;
        let frame = ts.ms_to_frame(ms);
        assert_eq!(frame, 30);
        let ms2 = ts.frame_to_ms(frame);
        assert!((ms2 - ms).abs() < 1.0);
    }
}
