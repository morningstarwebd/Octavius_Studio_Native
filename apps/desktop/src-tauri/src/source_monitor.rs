//! Source Monitor playback session (Phase 1).
//!
//! One independent decode session for reviewing a single original media
//! asset: its own clock, generation, pump thread and `FrameStream` (see
//! `commands/source_monitor.rs` for the Tauri surface). Decoding reuses the
//! Program Monitor's `FrameProvider` path (`media_providers::
//! open_provider_with_timeout`, GStreamer video / image provider) — this
//! module adds no new decoder. Frames ride ORPV v2 with
//! `PreviewContextKind::SourceLive` on a dedicated stream, so Source and
//! Program frames can never share a context.
//!
//! The pump thread advances the clock and publishes frames while playing;
//! seek/step/still publishes happen synchronously on the command path.
//! A monotonically bumped generation (per open) scopes every frame this
//! session emits, so a rapid source switch can never paint the previous
//! asset: stale frames fail the canvas admission gate generation check.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::frame_stream::FrameStream;
use crate::media_providers::Provider;
use crate::preview_identity::{FramePublishIdentity, PreviewContextKind};

/// Pure source transport clock (unit-tested below without any decoder).
#[derive(Clone, Debug, PartialEq)]
pub struct SourceClock {
    pub position_ms: f64,
    pub rate: f64,
    pub playing: bool,
}

impl SourceClock {
    pub fn new(position_ms: f64) -> Self {
        Self { position_ms, rate: 1.0, playing: false }
    }

    /// Advance by `dt`; clamps into `[0, duration_ms]` and stops at the
    /// ends in the direction of travel. Returns `playing` after the move.
    pub fn advance(&mut self, dt: Duration, duration_ms: f64) -> bool {
        if !self.playing || self.rate == 0.0 {
            return self.playing;
        }
        let delta = dt.as_secs_f64() * 1000.0 * self.rate;
        self.position_ms = (self.position_ms + delta).clamp(0.0, duration_ms.max(0.0));
        if (self.rate > 0.0 && self.position_ms >= duration_ms)
            || (self.rate < 0.0 && self.position_ms <= 0.0)
        {
            self.playing = false;
        }
        self.playing
    }

    pub fn seek(&mut self, position_ms: f64, duration_ms: f64) {
        self.position_ms = position_ms.clamp(0.0, duration_ms.max(0.0));
    }

    pub fn step_frames(&mut self, frames: i64, fps: f64, duration_ms: f64) {
        let step_ms = if fps > 0.0 { frames as f64 * 1000.0 / fps } else { 0.0 };
        self.seek(self.position_ms + step_ms, duration_ms);
    }
}

/// Shared session core: provider + clock + stop flag. The pump thread and
/// the command path both hold an `Arc` to this; closing a session flips
/// `stop` and drops the handle, and the pump exits on its next tick.
pub struct SourceCore {
    pub provider: Provider,
    pub clock: Mutex<SourceClock>,
    pub stop: AtomicBool,
    pub generation: u64,
    pub duration_ms: f64,
    pub fps: f64,
}

impl SourceCore {
    pub fn frame_index(&self, pts_ms: f64) -> u64 {
        if self.fps > 0.0 {
            ((pts_ms * self.fps) / 1000.0).round().max(0.0) as u64
        } else {
            0
        }
    }

    /// Decode the frame at `position_ms` and publish it on `stream`.
    pub fn send_at(&self, stream: &FrameStream, position_ms: f64) -> Result<(), String> {
        let frame =
            self.provider.get_frame(position_ms).map_err(|e| format!("{e:#}"))?;
        let identity = FramePublishIdentity {
            kind: PreviewContextKind::SourceLive,
            context_id: stream.context_id(),
            generation: self.generation,
            revision: 0,
            frame_index: self.frame_index(frame.pts_ms),
            timestamp_us: (frame.pts_ms * 1000.0).round() as i64,
        };
        stream.send_rgba(frame.width, frame.height, &frame.data, &identity);
        Ok(())
    }
}

/// Spawn the playback pump: while the clock is playing, advance it and
/// publish the frame at the new position; while paused, park cheaply.
pub fn spawn_pump(core: Arc<SourceCore>, stream: Arc<FrameStream>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut last = Instant::now();
        while !core.stop.load(Ordering::Relaxed) {
            let dt = last.elapsed();
            last = Instant::now();
            let (position_ms, playing, rate) = {
                let mut clock = core.clock.lock().unwrap_or_else(|p| p.into_inner());
                clock.advance(dt, core.duration_ms);
                (clock.position_ms, clock.playing, clock.rate)
            };
            if !playing {
                std::thread::sleep(Duration::from_millis(12));
                continue;
            }
            if core.send_at(&stream, position_ms).is_ok() {
                let fps = if core.fps > 0.0 { core.fps } else { 25.0 };
                let interval_ms =
                    (1000.0 / (fps * rate.abs().max(0.25))).clamp(4.0, 120.0);
                std::thread::sleep(Duration::from_millis(interval_ms as u64));
            } else {
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    })
}

/// Handle to the one active source session. Dropping the pump handle does
/// not join: `request_stop` flips the flag and the thread exits on its own.
pub struct SourceSessionHandle {
    pub session_id: String,
    pub asset_id: String,
    pub core: Arc<SourceCore>,
    /// Kept so the thread handle outlives installation; never joined
    /// (shutdown is stop-flag driven, the thread exits on its own tick).
    #[allow(dead_code)]
    pub pump: JoinHandle<()>,
}

impl SourceSessionHandle {
    pub fn request_stop(&self) {
        self.core.stop.store(true, Ordering::Relaxed);
    }
}

/// App-level source monitor state: the single active decode session plus
/// the counters that scope its identity. Retained review state (positions,
/// In/Out, markers) lives in the project, never here.
pub struct SourceMonitorState {
    pub current: Option<SourceSessionHandle>,
    /// Session id of an audio-only source (Phase 1b): no video core
    /// exists, transport commands route to the source audio session.
    pub audio_session_id: Option<String>,
    pub audio_duration_ms: f64,
    pub audio_fps: f64,
    generation: AtomicU64,
    next_session: AtomicU64,
}

impl Default for SourceMonitorState {
    fn default() -> Self {
        Self::new()
    }
}

impl SourceMonitorState {
    pub fn new() -> Self {
        Self {
            current: None,
            audio_session_id: None,
            audio_duration_ms: 0.0,
            audio_fps: 25.0,
            generation: AtomicU64::new(0),
            next_session: AtomicU64::new(0),
        }
    }

    /// Bump the supersession epoch. Called on every open so frames from a
    /// previous asset can never pass admission after a switch.
    pub fn bump_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    pub fn next_session_id(&self) -> String {
        let n = self.next_session.fetch_add(1, Ordering::Relaxed) + 1;
        format!("source-{n}")
    }

    /// Stop and remove the current session, if any. Returns its asset id.
    pub fn take_current(&mut self) -> Option<String> {
        self.audio_session_id = None;
        self.audio_duration_ms = 0.0;
        let handle = self.current.take()?;
        handle.request_stop();
        Some(handle.asset_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_advances_and_stops_at_end() {
        let mut clock = SourceClock::new(0.0);
        clock.playing = true;
        clock.rate = 1.0;
        assert!(clock.advance(Duration::from_millis(500), 1000.0));
        assert_eq!(clock.position_ms, 500.0);
        assert!(!clock.advance(Duration::from_millis(600), 1000.0));
        assert_eq!(clock.position_ms, 1000.0);
        assert!(!clock.playing);
    }

    #[test]
    fn clock_reverse_clamps_at_zero() {
        let mut clock = SourceClock::new(300.0);
        clock.playing = true;
        clock.rate = -2.0;
        assert!(!clock.advance(Duration::from_millis(200), 1000.0));
        assert_eq!(clock.position_ms, 0.0);
    }

    #[test]
    fn paused_clock_never_moves() {
        let mut clock = SourceClock::new(250.0);
        assert!(!clock.advance(Duration::from_secs(5), 1000.0));
        assert_eq!(clock.position_ms, 250.0);
    }

    #[test]
    fn seek_and_step_clamp_into_range() {
        let mut clock = SourceClock::new(0.0);
        clock.seek(5000.0, 1000.0);
        assert_eq!(clock.position_ms, 1000.0);
        clock.step_frames(-5, 25.0, 1000.0); // -200 ms at 25 fps
        assert_eq!(clock.position_ms, 800.0);
        clock.step_frames(-100, 25.0, 1000.0);
        assert_eq!(clock.position_ms, 0.0);
    }
}
