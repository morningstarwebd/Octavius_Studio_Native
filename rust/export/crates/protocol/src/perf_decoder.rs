//! Bounded, correlated decoder measurements (Stage C).
//!
//! Extends the one shared [`crate::perf`] schema with decoder request →
//! returned-frame samples. Both the `ner-decoder` crate (spawn site, buffer
//! coverage, prime/fetch) and `octavius-playback` (PTS mapping, returned dims)
//! already depend on `ner-protocol`, so there is still exactly ONE registry and
//! one sample definition. No second diagnostics architecture.
//!
//! Cost: the ring is gated by `perf().is_enabled()` — when sampling is off the
//! hot path reads one relaxed atomic and returns. Lifetime counters are
//! relaxed atomic bumps at sites that already know the fact.

use std::sync::atomic::AtomicU64;

use serde::{Deserialize, Serialize};

/// Fixed capacity of the decoder-sample ring (oldest overwritten).
pub const DECODE_RING_CAPACITY: usize = 1024;

/// One decoder observation. `event_kind` is `"spawn"`, `"request"` or
/// `"peek"`. Fields that do not apply to an event are `0`/`false`/empty —
/// never a sentinel — so a report can be read without special cases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecodeSample {
    pub at_ms: u64,
    pub event_kind: String,
    pub provider_key: String,
    // ---- time mapping (request) ----
    pub timeline_ms: f64,
    pub display_from_ms: f64,
    pub trim_from_ms: f64,
    pub source_ms: f64,
    // ---- PTS (peek / request) ----
    pub requested_pts_ms: f64,
    pub returned_pts_ms: f64,
    pub first_pts_ms: f64,
    pub buffer_earliest_ms: f64,
    pub buffer_latest_ms: f64,
    /// latest − earliest, in milliseconds. The direct measure of how much
    /// source time the decoder buffer actually covers.
    pub buffer_coverage_ms: f64,
    pub buffer_depth: u32,
    pub pushed: u64,
    pub served: u64,
    // ---- dimensions ----
    pub source_w: u32,
    pub source_h: u32,
    /// FFmpeg output dimensions RECORDED AT THE SPAWN SITE from the typed
    /// config — never inferred from source metadata.
    pub spawn_w: u32,
    pub spawn_h: u32,
    /// max_edge from the typed `PreviewDecodeConfig` at the spawn site.
    pub max_edge: u32,
    /// Returned-frame dimensions recorded INDEPENDENTLY from the delivered
    /// `VideoFrame`, not from config or source metadata.
    pub returned_w: u32,
    pub returned_h: u32,
    pub returned_bytes: u64,
    // ---- outcomes ----
    pub hit: bool,
    pub miss_reason: String,
    pub prime_us: u64,
    pub fetch_us: u64,
    pub stall_count: u64,
    pub restart_count: u64,
    pub fallback_count: u64,
    pub requested_fps: f64,
    pub seek_ms: f64,
}

impl Default for DecodeSample {
    fn default() -> Self {
        Self {
            at_ms: 0,
            event_kind: String::new(),
            provider_key: String::new(),
            timeline_ms: 0.0,
            display_from_ms: 0.0,
            trim_from_ms: 0.0,
            source_ms: 0.0,
            requested_pts_ms: 0.0,
            returned_pts_ms: 0.0,
            first_pts_ms: 0.0,
            buffer_earliest_ms: 0.0,
            buffer_latest_ms: 0.0,
            buffer_coverage_ms: 0.0,
            buffer_depth: 0,
            pushed: 0,
            served: 0,
            source_w: 0,
            source_h: 0,
            spawn_w: 0,
            spawn_h: 0,
            max_edge: 0,
            returned_w: 0,
            returned_h: 0,
            returned_bytes: 0,
            hit: false,
            miss_reason: String::new(),
            prime_us: 0,
            fetch_us: 0,
            stall_count: 0,
            restart_count: 0,
            fallback_count: 0,
            requested_fps: 0.0,
            seek_ms: 0.0,
        }
    }
}

/// Bounded overwrite-oldest ring of decode samples.
#[derive(Debug)]
pub struct DecodeRing {
    buf: Vec<DecodeSample>,
    cursor: usize,
    written: u64,
}

impl Default for DecodeRing {
    fn default() -> Self {
        Self::new()
    }
}

impl DecodeRing {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(DECODE_RING_CAPACITY),
            cursor: 0,
            written: 0,
        }
    }

    pub fn push(&mut self, sample: DecodeSample) {
        self.written += 1;
        if self.buf.len() < DECODE_RING_CAPACITY {
            self.buf.push(sample);
            self.cursor = self.buf.len() % DECODE_RING_CAPACITY;
        } else {
            self.buf[self.cursor] = sample;
            self.cursor = (self.cursor + 1) % DECODE_RING_CAPACITY;
        }
    }

    pub fn snapshot(&self) -> Vec<DecodeSample> {
        if self.buf.len() < DECODE_RING_CAPACITY {
            return self.buf.clone();
        }
        let mut out = Vec::with_capacity(self.buf.len());
        out.extend_from_slice(&self.buf[self.cursor..]);
        out.extend_from_slice(&self.buf[..self.cursor]);
        out
    }

    pub fn clear(&mut self) {
        self.buf.clear();
        self.cursor = 0;
        self.written = 0;
    }

    pub fn written(&self) -> u64 {
        self.written
    }
}

/// Lifetime decode counters. Relaxed atomic bumps at known facts.
#[derive(Debug, Default)]
pub struct DecodeCounters {
    pub spawns: AtomicU64,
    pub hits: AtomicU64,
    pub misses: AtomicU64,
    pub stall_count: AtomicU64,
    pub fallback_count: AtomicU64,
    pub miss_dead_tail: AtomicU64,
    pub miss_not_covering: AtomicU64,
    pub miss_buffer_empty: AtomicU64,
    pub prime_total_us: AtomicU64,
    pub fetch_total_us: AtomicU64,
}

/// Plain-values snapshot of the decode counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodeCounterSnapshot {
    pub spawns: u64,
    pub hits: u64,
    pub misses: u64,
    pub stall_count: u64,
    pub fallback_count: u64,
    pub miss_dead_tail: u64,
    pub miss_not_covering: u64,
    pub miss_buffer_empty: u64,
    pub prime_total_us: u64,
    pub fetch_total_us: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_ring_is_bounded_and_keeps_the_newest() {
        let mut ring = DecodeRing::new();
        for i in 0..(DECODE_RING_CAPACITY as u64 + 9) {
            ring.push(DecodeSample {
                provider_key: i.to_string(),
                ..Default::default()
            });
        }
        let snap = ring.snapshot();
        assert_eq!(snap.len(), DECODE_RING_CAPACITY);
        assert_eq!(snap[0].provider_key, "9");
        assert_eq!(ring.written(), DECODE_RING_CAPACITY as u64 + 9);
    }
}
