//! Playback transport — port of `live-playhead.ts` + `media-playhead.ts`.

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
}

#[cfg(test)]
mod tests {
    use super::*;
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
