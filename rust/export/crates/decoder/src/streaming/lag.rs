//! Synthetic-PTS lag detection and re-anchor policy for one live window.
//!
//! The decoder stamps frames with `seek + frames_produced * frame_duration`,
//! while the renderer requests the wall-clock playhead. Under a sustained
//! decode-rate deficit every produced frame is older than the request and is
//! discarded as stale. Because those discards advance `last_served_ms`, the
//! coverage predicate still reports the window as healthy. The non-blocking
//! peek records a lag episode here; the warmer consumes it and re-anchors the
//! consumer's own window off the render thread.

use tracing::{debug, info};

use super::types::{lock_state, Shared, StreamState, StreamingVideoProvider};

/// How many frames of lag must be observed before the warmer re-anchors.
/// Below this, a single slow frame is just jitter and must not restart ffmpeg.
pub(crate) const REANCHOR_LAG_FRAMES: f64 = 4.0;

/// Minimum interval between re-anchors of one window, so a permanently
/// decode-bound source cannot turn into an ffmpeg respawn per render tick.
pub(crate) const REANCHOR_COOLDOWN_MS: u64 = 500;

impl StreamingVideoProvider {
    /// True when enough time has passed since the last re-anchor. Provider-wide
    /// on purpose: a replacement child has fresh `Shared` state.
    pub(crate) fn reanchor_cooldown_ok(&self) -> bool {
        self.last_reanchor_at.lock().unwrap().map_or(true, |last| {
            last.elapsed() >= std::time::Duration::from_millis(REANCHOR_COOLDOWN_MS)
        })
    }

    /// Stamp a completed re-anchor.
    pub(crate) fn note_reanchor(&self) {
        *self.last_reanchor_at.lock().unwrap() = Some(std::time::Instant::now());
    }

    /// Consume a recorded lag episode for this consumer and re-anchor its own
    /// window off the render thread. Returns true when a replacement child
    /// was actually spawned (so the caller can skip normal coverage work).
    pub(crate) fn reanchor_lagging_window(
        &self,
        time_ms: f64,
        frame_duration_ms: f64,
        consumer: &str,
        tick: u64,
    ) -> bool {
        if !self.reanchor_cooldown_ok() {
            return false;
        }
        let target = {
            let state = lock_state(&self.state, "prime_for.lag");
            match &*state {
                StreamState::Live(streams) => streams
                    .iter()
                    .filter(|stream| consumer.is_empty() || stream.consumer == consumer)
                    .find_map(|stream| stream.shared.take_reanchor()),
                StreamState::Idle => None,
            }
        };
        let Some(target) = target else {
            return false;
        };
        let reanchor_t0 = std::time::Instant::now();
        match self.reposition_live_shared(target, frame_duration_ms, consumer) {
            Ok(_) => {
                // Provider-wide: a replacement child has fresh Shared state.
                self.note_reanchor();
                info!(
                    target: "native_preview",
                    live_tick = tick,
                    requested_source_ms = time_ms,
                    reanchor_target_ms = target,
                    consumer = consumer,
                    reanchor_us = reanchor_t0.elapsed().as_micros() as u64,
                    restarts = self.stream_restarts(),
                    "video.lag-reanchor-stream-ready",
                );
                true
            }
            Err(error) => {
                // Deferral (pool full) is honest: fall through to normal
                // coverage handling rather than killing a live cursor.
                debug!(
                    target: "native_preview",
                    live_tick = tick,
                    consumer = consumer,
                    error = %error,
                    "video.lag-reanchor-deferred",
                );
                false
            }
        }
    }
}

impl Shared {
    /// Record that the peek had to discard frames more than
    /// `REANCHOR_LAG_FRAMES` behind the request. Coalesced per episode; the
    /// rate limit is provider-wide so a replacement child inherits it.
    pub(crate) fn note_lag(&self, target_ms: f64, frame_duration_ms: f64) {
        let mut slot = self.reanchor_target_ms.lock().unwrap();
        let threshold = frame_duration_ms * REANCHOR_LAG_FRAMES;
        if slot.map_or(true, |prev| target_ms >= prev + threshold) {
            *slot = Some(target_ms);
        }
    }

    /// Consume a pending re-anchor target. The caller stamps the provider-wide
    /// cooldown after a successful reposition.
    pub(crate) fn take_reanchor(&self) -> Option<f64> {
        self.reanchor_target_ms.lock().unwrap().take()
    }
}
