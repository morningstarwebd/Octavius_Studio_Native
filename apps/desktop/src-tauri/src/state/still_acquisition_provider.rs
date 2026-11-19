//! `FrameProvider` adapter that routes still acquisition through the bounded
//! executor while keeping the shared lookup strictly non-blocking (v13 P4).

use super::still_acquisition::StillExecutor;
use super::still_acquisition_types::{StillError, StillRequest};
use crate::preview_loop::StillQuality;
use crate::preview_diag::Correlation;
use anyhow::{anyhow, Result};
use ner_decoder::{DecodeTimeline, FrameProvider, VideoFrame};
use ner_protocol::perf::StillSourceRef;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Wraps one cached shared provider for the duration of one still render.
///
/// `try_get_frame_for` stays a pure non-blocking peek on the shared cursor.
/// Only `get_frame` (the still/blocking path) may submit to the executor. The
/// still's cancel token is installed solely on the private fallback child by
/// `ProviderStillDecode`; it is NEVER installed on `shared`.
#[derive(Clone)]
pub struct StillAcquiringProvider {
    shared: Arc<dyn FrameProvider>,
    executor: Arc<StillExecutor>,
    provider_key: String,
    generation: u64,
    revision: u64,
    request_id: u64,
    quality: StillQuality,
    cancel: Arc<AtomicBool>,
}

impl StillAcquiringProvider {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        shared: Arc<dyn FrameProvider>,
        executor: Arc<StillExecutor>,
        provider_key: String,
        generation: u64,
        revision: u64,
        request_id: u64,
        quality: StillQuality,
        cancel: Arc<AtomicBool>,
    ) -> Self {
        Self { shared, executor, provider_key, generation, revision, request_id, quality, cancel }
    }
}

impl FrameProvider for StillAcquiringProvider {
    fn dimensions(&self) -> (u32, u32) { self.shared.dimensions() }
    fn set_decode_config(&self, c: ner_decoder::PreviewDecodeConfig) { self.shared.set_decode_config(c); }
    fn decode_config(&self) -> ner_decoder::PreviewDecodeConfig { self.shared.decode_config() }
    fn duration_ms(&self) -> f64 { self.shared.duration_ms() }
    fn fps(&self) -> f64 { self.shared.fps() }
    fn stall_summary(&self) -> Option<ner_decoder::DecodeStallSummary> { self.shared.stall_summary() }
    fn stream_diagnostics(&self) -> Option<ner_decoder::StreamDiagnostics> { self.shared.stream_diagnostics() }
    fn note_live_tick(&self, tick: u64) { self.shared.note_live_tick(tick); }
    fn frame_context(&self) -> Option<u64> { self.shared.frame_context() }
    fn note_frame_index(&self, i: u64) { self.shared.note_frame_index(i); }

    /// Non-blocking shared peek — the definitive primary rule.
    fn try_get_frame(&self, time_ms: f64) -> Option<VideoFrame> {
        self.shared.try_get_frame(time_ms)
    }
    fn try_get_frame_for(&self, consumer: &str, time_ms: f64) -> Option<VideoFrame> {
        self.shared.try_get_frame_for(consumer, time_ms)
    }

    /// The ONLY blocking path: shared peek first, private executor on miss.
    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
        if let Some(frame) = self.shared.try_get_frame_for(&self.provider_key, time_ms) {
            return Ok(frame);
        }
        let req = StillRequest {
            request_id: self.request_id,
            generation: self.generation,
            revision: self.revision,
            provider_key: self.provider_key.clone(),
            source_ref: StillSourceRef::from_source_ms(time_ms),
            source_ms: time_ms,
            quality: self.quality,
            cancel: Arc::clone(&self.cancel),
            correlation: Correlation::new(self.request_id, 0, self.generation, self.revision, time_ms),
            provider: self.shared.clone(),
        };
        let ticket = self.executor.submit(req);
        // Outer bound: one decode attempt + cancellation-to-release. Never
        // unbounded; a timed-out worker is quarantined by the executor.
        let deadline = Instant::now()
            + Duration::from_millis(
                super::still_acquisition_types::STILL_DECODE_TIMEOUT.as_millis() as u64
                    + super::still_acquisition_types::CANCEL_TO_RELEASE_BOUND.as_millis() as u64,
            );
        match ticket.wait(&self.executor, deadline) {
            Ok(frame) => Ok(frame),
            Err(e) => Err(anyhow!("still acquisition rejected: {e:?}")),
        }
    }

    /// Delegate to the shared provider's private one-shot factory. It creates
    /// a NEW private provider from the shared metadata — the shared child is
    /// never touched and no cancel flag is installed on it.
    fn decode_still_for(
        &self,
        consumer: &str,
        source_ms: f64,
        cancel: Arc<AtomicBool>,
        timeline: Arc<DecodeTimeline>,
        timeout: Duration,
    ) -> Result<VideoFrame> {
        self.shared.decode_still_for(consumer, source_ms, cancel, timeline, timeout)
    }

    fn prime_for(&self, time_ms: f64) { self.shared.prime_for(time_ms); }
    fn prime_for_consumer(&self, consumer: &str, time_ms: f64) {
        self.shared.prime_for_consumer(consumer, time_ms);
    }
}

// Compile-time guard: the adapter must be object-safe and Send+Sync like the
// trait it implements (used behind Arc<dyn FrameProvider> in snapshots).
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<StillAcquiringProvider>();
    let _ = StillError::Cancelled;
};
