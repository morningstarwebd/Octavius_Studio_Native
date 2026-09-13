//! Playback clock — audio-master sync. Mirrors the TS
//! `playback-coordinator` boundary state machine, but native.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
    Seeking,
    Buffering,
}

pub struct PlaybackClock {
    state: PlaybackState,
    /// Timeline position in ms when clock last changed state
    base_ms: f64,
    /// Instant when `base_ms` was valid
    base_instant: Instant,
    /// Playback rate (1.0 = realtime)
    rate: f64,
    /// Loop region
    loop_in: Option<f64>,
    loop_out: Option<f64>,
}

impl PlaybackClock {
    pub fn new() -> Self {
        Self {
            state: PlaybackState::Stopped,
            base_ms: 0.0,
            base_instant: Instant::now(),
            rate: 1.0,
            loop_in: None,
            loop_out: None,
        }
    }

    pub fn state(&self) -> PlaybackState { self.state }
    pub fn rate(&self) -> f64 { self.rate }

    pub fn play(&mut self) {
        if self.state == PlaybackState::Playing { return; }
        self.base_instant = Instant::now();
        self.state = PlaybackState::Playing;
    }

    pub fn pause(&mut self) {
        if self.state != PlaybackState::Playing { return; }
        self.base_ms = self.now_ms();
        self.base_instant = Instant::now();
        self.state = PlaybackState::Paused;
    }

    pub fn stop(&mut self) {
        self.base_ms = 0.0;
        self.base_instant = Instant::now();
        self.state = PlaybackState::Stopped;
    }

    pub fn seek(&mut self, ms: f64) {
        let clamped = ms.max(0.0);
        self.base_ms = clamped;
        self.base_instant = Instant::now();
        // If playing, keep playing from new position; else stay paused/seeking
        if self.state == PlaybackState::Playing {
            // keep playing
        } else {
            self.state = PlaybackState::Paused;
        }
    }

    pub fn set_rate(&mut self, rate: f64) {
        // Preserve current position
        let now = self.now_ms();
        self.base_ms = now;
        self.base_instant = Instant::now();
        self.rate = rate.clamp(0.1, 10.0);
    }

    pub fn set_loop(&mut self, loop_in: Option<f64>, loop_out: Option<f64>) {
        self.loop_in = loop_in;
        self.loop_out = loop_out;
    }

    /// Current timeline time in ms. Handles looping when both marks set.
    pub fn now_ms(&self) -> f64 {
        match self.state {
            PlaybackState::Playing => {
                let elapsed = self.base_instant.elapsed().as_secs_f64() * 1000.0 * self.rate;
                let mut t = self.base_ms + elapsed;
                if let (Some(li), Some(lo)) = (self.loop_in, self.loop_out) {
                    if lo > li && t >= lo {
                        // Loop: wrap within [li, lo)
                        let dur = lo - li;
                        t = li + (t - li) % dur;
                        // Update base so we don't accumulate drift
                        // (deferred to caller via `poll_loop_wrap`)
                    }
                }
                t
            }
            _ => self.base_ms,
        }
    }

    /// Call each frame to handle loop wrap bookkeeping
    pub fn poll_loop_wrap(&mut self) -> Option<f64> {
        if self.state != PlaybackState::Playing { return None; }
        let t = self.now_ms();
        if let (Some(li), Some(lo)) = (self.loop_in, self.loop_out) {
            if lo > li && t >= lo {
                let wrapped = li + (t - li) % (lo - li);
                self.base_ms = wrapped;
                self.base_instant = Instant::now();
                return Some(wrapped);
            }
        }
        None
    }
}

impl Default for PlaybackClock {
    fn default() -> Self { Self::new() }
}

/// Audio clock wraps `PlaybackClock` but driven by actual audio device time
/// when audio is present (WASAPI position). For now, delegates to playback clock.
pub struct AudioClock {
    inner: PlaybackClock,
}

impl AudioClock {
    pub fn new() -> Self { Self { inner: PlaybackClock::new() } }
    pub fn now_ms(&self) -> f64 { self.inner.now_ms() }
    pub fn inner_mut(&mut self) -> &mut PlaybackClock { &mut self.inner }
}
