//! Playback transport — port of `live-playhead.ts` + `media-playhead.ts` +
//! `scene/preview-transport.tsx` + `engine/capability-map.ts` transport rows.
//!
//! Source-derived rules:
//! - STOP = `setPlaying(false) + setPlayhead(0) + seekPlayer(0)`.
//! - scrub/seek pauses (`use-timeline-events.ts` SEEK → `setPlaying(false)`).
//! - end of content pauses (Remotion `<Player loop={false}>` parity).
//! - `SET_PLAYBACK_RATE` clamps to `[0.1, 4]` (engine-core reducer rule).
//! - frame step = `±1000/fps` (`preview-transport.tsx` step back/forward +
//!   `Math.floor((t / 1000) * fps)` frame mapping).
//! - mark-in/out loop wrap (existing `advance` behavior).
//!
//! The engine clock is the per-frame authority (live-playhead split); the
//! desktop layer mirrors it into the `Store` via `SET_PLAYHEAD` (history-
//! excluded, like the TS ~10Hz store throttle but lossless natively).

/// Clamp matching the `SET_PLAYBACK_RATE` reducer rule.
pub fn clamp_playback_rate(rate: f64) -> f64 {
    if rate.is_nan() {
        return 1.0;
    }
    rate.max(0.1).min(4.0)
}

/// TS play/pause/loop transport state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportState {
    pub playing: bool,
    pub playhead_ms: f64,
    pub playback_rate: f64,
    pub loop_enabled: bool,
    pub loop_in_ms: f64,
    pub loop_out_ms: f64,
}

impl Default for TransportState {
    fn default() -> Self {
        Self {
            playing: false,
            playhead_ms: 0.0,
            playback_rate: 1.0,
            loop_enabled: false,
            loop_in_ms: 0.0,
            loop_out_ms: 0.0,
        }
    }
}

/// Native playback engine (frame production via ner-evaluation in N5).
#[derive(Debug, Default)]
pub struct PlaybackEngine {
    pub transport: TransportState,
}

impl PlaybackEngine {
    pub fn new() -> Self {
        Self::default()
    }
    /// Advance clock by dt; applies mark-in/out loop clamp (TS loop behavior).
    pub fn advance(&mut self, dt_ms: f64) {
        if !self.transport.playing {
            return;
        }
        let mut t = self.transport.playhead_ms + dt_ms * self.transport.playback_rate;
        if self.transport.loop_enabled
            && self.transport.loop_out_ms > self.transport.loop_in_ms
            && t >= self.transport.loop_out_ms
        {
            t = self.transport.loop_in_ms + (t - self.transport.loop_out_ms);
        }
        self.transport.playhead_ms = t.max(0.0);
    }

    /// SET_PLAYING(true). Restart from 0 when parked at/past the end, so
    /// play-after-end replays instead of sitting paused at the boundary.
    pub fn play(&mut self, upper_ms: f64) {
        if self.transport.playhead_ms >= upper_ms {
            self.transport.playhead_ms = 0.0;
        }
        self.transport.playing = true;
    }

    /// SET_PLAYING(false).
    pub fn pause(&mut self) {
        self.transport.playing = false;
    }

    /// STOP: pause + return to 0 (capability-map transport row).
    pub fn stop(&mut self) {
        self.transport.playing = false;
        self.transport.playhead_ms = 0.0;
    }

    /// Scrub/seek: clamp into content and pause (TS SEEK pauses playback).
    pub fn seek(&mut self, time_ms: f64, upper_ms: f64) {
        self.transport.playing = false;
        self.transport.playhead_ms = time_ms.max(0.0).min(upper_ms.max(0.0));
    }

    /// Frame step (`preview-transport.tsx` step back/forward). A step is a
    /// seek, so it pauses like every other user scrub.
    pub fn step_frame(&mut self, direction: i32, fps: f64, upper_ms: f64) {
        let step = 1000.0 / fps.max(1e-6);
        self.seek(
            self.transport.playhead_ms + direction as f64 * step,
            upper_ms,
        );
    }

    /// One clock tick: advance, then pause exactly at the content end when
    /// not looping (Remotion `loop={false}` parity). Returns true while
    /// playing after the tick.
    pub fn tick(&mut self, dt_ms: f64, upper_ms: f64) -> bool {
        if !self.transport.playing {
            return false;
        }
        self.advance(dt_ms);
        if !(self.transport.loop_enabled && self.transport.loop_out_ms > self.transport.loop_in_ms)
            && self.transport.playhead_ms >= upper_ms
        {
            self.transport.playhead_ms = upper_ms.max(0.0);
            self.transport.playing = false;
            return false;
        }
        true
    }

    /// Mirror the engine store truth (SET_PLAYING / SET_PLAYHEAD /
    /// SET_PLAYBACK_RATE writes from any other surface) into the clock.
    pub fn sync_from_store(&mut self, playhead_ms: f64, playing: bool, rate: f64) {
        self.transport.playhead_ms = playhead_ms.max(0.0);
        self.transport.playing = playing;
        self.transport.playback_rate = clamp_playback_rate(rate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_stop_seek_step_and_pause_at_end() {
        let mut e = PlaybackEngine::new();
        // play → tick advances
        e.play(3000.0);
        assert!(e.tick(500.0, 3000.0));
        assert_eq!(e.transport.playhead_ms, 500.0);
        // pause freezes the clock
        e.pause();
        assert!(!e.tick(500.0, 3000.0));
        assert_eq!(e.transport.playhead_ms, 500.0);
        // seek clamps + pauses
        e.play(3000.0);
        e.seek(9999.0, 3000.0);
        assert!(!e.transport.playing);
        assert_eq!(e.transport.playhead_ms, 3000.0);
        e.seek(-50.0, 3000.0);
        assert_eq!(e.transport.playhead_ms, 0.0);
        // frame step = ±1000/fps
        e.step_frame(1, 30.0, 3000.0);
        assert!((e.transport.playhead_ms - 1000.0 / 30.0).abs() < 1e-9);
        e.step_frame(-1, 30.0, 3000.0);
        assert_eq!(e.transport.playhead_ms, 0.0);
        // stop = pause + return to 0
        e.play(3000.0);
        e.tick(100.0, 3000.0);
        e.stop();
        assert!(!e.transport.playing);
        assert_eq!(e.transport.playhead_ms, 0.0);
        // reaching the end pauses exactly at the boundary
        e.play(3000.0);
        e.transport.playhead_ms = 2900.0;
        assert!(!e.tick(200.0, 3000.0));
        assert!(!e.transport.playing);
        assert_eq!(e.transport.playhead_ms, 3000.0);
        // play-after-end restarts from 0
        e.play(3000.0);
        assert!(e.transport.playing);
        assert_eq!(e.transport.playhead_ms, 0.0);
        // rate clamp mirrors the SET_PLAYBACK_RATE reducer rule
        e.sync_from_store(100.0, true, 99.0);
        assert_eq!(e.transport.playback_rate, 4.0);
        assert_eq!(e.transport.playhead_ms, 100.0);
    }

    #[test]
    fn loop_clamps_like_ts_mark_in_out() {
        let mut e = PlaybackEngine::new();
        e.transport.playing = true;
        e.transport.loop_enabled = true;
        e.transport.loop_in_ms = 0.0;
        e.transport.loop_out_ms = 1000.0;
        e.transport.playhead_ms = 900.0;
        e.advance(200.0);
        assert!(e.transport.playhead_ms < 1000.0);
    }
}
