//! Frame scheduler — decides what to render, when, and at what quality.
//! Pulls timeline evaluation → render-graph → GPU, with frame-cache short-circuit.

use crate::clock::PlaybackClock;

#[derive(Debug, Clone)]
pub struct FrameRequest {
    pub time_ms: f64,
    pub width: u32,
    pub height: u32,
    pub quality: RenderQuality,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderQuality {
    Draft,
    Preview,
    Full,
}

pub struct PlaybackScheduler {
    // In M3 final, holds: Arc<EngineStore>, Arc<AssetRegistry>, GpuDevice, FrameCache
}

impl PlaybackScheduler {
    pub fn new() -> Self { Self {} }

    /// Compute the next frame request from clock + project state
    pub fn next_request(&self, clock: &PlaybackClock, fps: f64, width: u32, height: u32) -> FrameRequest {
        FrameRequest {
            time_ms: clock.now_ms(),
            width,
            height,
            quality: RenderQuality::Preview,
        }
    }

    /// Frame time in ms for given fps
    pub fn frame_duration_ms(fps: f64) -> f64 { 1000.0 / fps }

    /// Snap time to nearest frame boundary
    pub fn snap_to_frame(time_ms: f64, fps: f64) -> f64 {
        let frame = (time_ms / 1000.0 * fps).round();
        frame / fps * 1000.0
    }
}

impl Default for PlaybackScheduler {
    fn default() -> Self { Self::new() }
}
