//! Time-domain waveform envelopes.
//!
//! The timeline draws a min/max envelope (not a sample-accurate plot): one
//! bucket per displayed pixel column, holding the bucket's `min`, `max`,
//! `peak` and `rms`. `waveform_pyramid` derives coarser levels by MERGING
//! adjacent buckets of the finest level, so a zoomed-out view never needs a
//! second decode of the source file — the cache story is "decode once,
//! bucket down".
//!
//! Channels are combined as an envelope: `min` is the minimum across all
//! channels and `max` the maximum, which is what a stereo timeline lane shows.

use serde::{Deserialize, Serialize};

/// One column of the waveform envelope. `min <= 0 <= max` in normal audio;
/// `peak` is `max(|min|, |max|)` for the fast "is there signal" test.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PeakBucket {
    pub min: f32,
    pub max: f32,
    pub peak: f32,
    pub rms: f32,
}

impl PeakBucket {
    pub const SILENT: Self = Self {
        min: 0.0,
        max: 0.0,
        peak: 0.0,
        rms: 0.0,
    };

    /// Energy-weighted merge of two buckets. Public so the native waveform
    /// service can re-bucket a cached fine level for an arbitrary zoom window
    /// without decoding the source again.
    pub fn merge(a: Self, b: Self, frames_a: usize, frames_b: usize) -> Self {
        let energy = (a.rms as f64).powi(2) * frames_a as f64
            + (b.rms as f64).powi(2) * frames_b as f64;
        let n = (frames_a + frames_b).max(1) as f64;
        let rms = (energy / n).sqrt() as f32;
        let min = a.min.min(b.min);
        let max = a.max.max(b.max);
        Self {
            min,
            max,
            peak: min.abs().max(max.abs()),
            rms,
        }
    }
}

/// One resolution of the envelope. `frames_per_bucket` is uniform across the
/// level (the last bucket may be shorter), which is what makes merging exact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformLevel {
    /// Buckets requested (the level never returns more than this).
    pub bucket_count: usize,
    pub frames_per_bucket: usize,
    /// Total frames the level covers (the source length).
    pub frames: usize,
    pub buckets: Vec<PeakBucket>,
}

impl WaveformLevel {
    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }

    /// Index range `[start, end)` of source frames covered by bucket `i`.
    pub fn bucket_range(&self, i: usize) -> (usize, usize) {
        let start = i.saturating_mul(self.frames_per_bucket);
        let end = (start + self.frames_per_bucket).min(self.frames);
        (start.min(self.frames), end)
    }
}

/// Frames per bucket for a requested bucket count: `ceil(frames / requested)`,
/// at least 1. Returning the divisor (not the bucket count) keeps every bucket
/// the same width, so a coarser level is always an exact pair-merge.
pub fn frames_per_bucket(frames: usize, requested: usize) -> usize {
    if frames == 0 || requested == 0 {
        return 0;
    }
    frames.div_ceil(requested).max(1)
}

/// Clamp a requested resolution to something a UI can actually draw.
pub fn clamp_buckets(requested: usize) -> usize {
    requested.clamp(1, 1 << 16)
}

/// Build one envelope level in a single pass over the source.
pub fn waveform_level(
    channels: &[Vec<f32>],
    frames: usize,
    requested_buckets: usize,
) -> WaveformLevel {
    let requested = clamp_buckets(requested_buckets);
    let fpb = frames_per_bucket(frames, requested);
    if fpb == 0 {
        return WaveformLevel {
            bucket_count: 0,
            frames_per_bucket: 0,
            frames,
            buckets: Vec::new(),
        };
    }
    let count = frames.div_ceil(fpb);
    let mut buckets = Vec::with_capacity(count);
    for i in 0..count {
        let start = i * fpb;
        let end = (start + fpb).min(frames);
        buckets.push(bucket_over(channels, start, end));
    }
    WaveformLevel {
        bucket_count: count,
        frames_per_bucket: fpb,
        frames,
        buckets,
    }
}

fn bucket_over(channels: &[Vec<f32>], start: usize, end: usize) -> PeakBucket {
    let mut min = 0.0f32;
    let mut max = 0.0f32;
    let mut energy = 0.0f64;
    let mut counted = 0usize;
    for ch in channels {
        let hi = end.min(ch.len());
        for &s in ch.iter().take(hi).skip(start) {
            accumulate(&mut min, &mut max, &mut energy, &mut counted, s);
        }
    }
    finish(min, max, energy, counted)
}

#[inline]
fn accumulate(min: &mut f32, max: &mut f32, energy: &mut f64, counted: &mut usize, s: f32) {
    if s < *min {
        *min = s;
    }
    if s > *max {
        *max = s;
    }
    *energy += (s as f64) * (s as f64);
    *counted += 1;
}

#[inline]
fn finish(min: f32, max: f32, energy: f64, counted: usize) -> PeakBucket {
    let rms = if counted == 0 {
        0.0
    } else {
        (energy / counted as f64).sqrt() as f32
    };
    PeakBucket {
        min,
        max,
        peak: min.abs().max(max.abs()),
        rms,
    }
}

fn bucket_over_interleaved(
    samples: &[f32],
    channels: usize,
    start: usize,
    end: usize,
) -> PeakBucket {
    let mut min = 0.0f32;
    let mut max = 0.0f32;
    let mut energy = 0.0f64;
    let mut counted = 0usize;
    let ch = channels.max(1);
    for frame in start..end.min(samples.len() / ch) {
        for c in 0..ch {
            accumulate(
                &mut min,
                &mut max,
                &mut energy,
                &mut counted,
                samples[frame * ch + c],
            );
        }
    }
    finish(min, max, energy, counted)
}

/// Same envelope as [`waveform_level`], built directly from interleaved PCM.
/// The bounded window decoder already owns one interleaved `Vec<f32>`; making
/// a planar copy just to fold buckets doubled peak memory and introduced an
/// infallible per-channel `Vec::with_capacity(frames)` allocation (6,144,000
/// bytes for one 32 s / 48 kHz channel) that aborted under commit pressure.
pub fn waveform_level_interleaved(
    samples: &[f32],
    channels: usize,
    frames: usize,
    requested_buckets: usize,
) -> WaveformLevel {
    let requested = clamp_buckets(requested_buckets);
    let fpb = frames_per_bucket(frames, requested);
    if fpb == 0 {
        return WaveformLevel {
            bucket_count: 0,
            frames_per_bucket: 0,
            frames,
            buckets: Vec::new(),
        };
    }
    let count = frames.div_ceil(fpb);
    let mut buckets = Vec::new();
    if buckets.try_reserve_exact(count).is_err() {
        ner_protocol::resource_pressure::record_allocation_pressure(
            ner_protocol::resource_pressure::AllocationPressure {
                tag: "waveform_level_interleaved",
                requested_bytes: count.saturating_mul(std::mem::size_of::<PeakBucket>()),
            },
        );
        // Return an empty level: the caller treats it as "no waveform" and
        // the session stays alive instead of aborting the whole process.
        return WaveformLevel {
            bucket_count: 0,
            frames_per_bucket: fpb,
            frames,
            buckets: Vec::new(),
        };
    }
    for i in 0..count {
        let start = i * fpb;
        let end = (start + fpb).min(frames);
        buckets.push(bucket_over_interleaved(samples, channels, start, end));
    }
    WaveformLevel {
        bucket_count: count,
        frames_per_bucket: fpb,
        frames,
        buckets,
    }
}

/// Multiresolution pyramid: `levels[0]` is the finest (most buckets),
/// `levels[n]` has half the resolution of `levels[n-1]`. Every level after the
/// first is a pair-merge of the previous one — no re-decode, no re-scan.
pub fn waveform_pyramid(
    channels: &[Vec<f32>],
    frames: usize,
    base_buckets: usize,
    levels: usize,
) -> Vec<WaveformLevel> {
    let mut out = Vec::with_capacity(levels.max(1));
    if frames == 0 || levels == 0 {
        return out;
    }
    let mut level = waveform_level(channels, frames, base_buckets);
    out.push(level.clone());
    while out.len() < levels && level.buckets.len() > 1 {
        level = coarsen(&level);
        out.push(level.clone());
    }
    out
}

/// Re-bucket a fine envelope over a source frame range into `requested`
/// output buckets. The native waveform service decodes once at fine
/// resolution, then serves every zoom/scroll window by exact energy-weighted
/// merges — accuracy is preserved and no second decode is needed.
pub fn slice_and_merge(
    level: &WaveformLevel,
    start_frame: usize,
    end_frame: usize,
    requested: usize,
) -> WaveformLevel {
    let empty = || WaveformLevel {
        bucket_count: 0,
        frames_per_bucket: 0,
        frames: 0,
        buckets: Vec::new(),
    };
    if level.frames == 0 || requested == 0 || end_frame <= start_frame {
        return empty();
    }
    let end_frame = end_frame.min(level.frames);
    let fpb = level.frames_per_bucket.max(1);
    let first = start_frame / fpb;
    let last = end_frame.div_ceil(fpb).min(level.buckets.len());
    if last <= first {
        return empty();
    }
    // Use the same uniform-frame divisor as `waveform_level` so a sliced
    // window has the same bucket count as a direct decode of that window.
    let span = end_frame - start_frame;
    let out_fpb = frames_per_bucket(span, clamp_buckets(requested));
    let count = span.div_ceil(out_fpb);
    let mut buckets = Vec::with_capacity(count);
    for i in 0..count {
        let lo = start_frame + i * out_fpb;
        let hi = (lo + out_fpb).min(end_frame);
        let k_first = lo / fpb;
        let k_last = hi.div_ceil(fpb).min(level.buckets.len());
        let mut acc: Option<(PeakBucket, usize)> = None;
        for k in k_first..k_last {
            let (s, e) = level.bucket_range(k);
            let clip_lo = s.max(lo);
            let clip_hi = e.min(hi);
            let overlap = clip_hi.saturating_sub(clip_lo);
            if overlap == 0 {
                continue;
            }
            let b = level.buckets[k];
            acc = Some(match acc {
                None => (b, overlap),
                Some((prior, frames)) => (
                    PeakBucket::merge(prior, b, frames, overlap),
                    frames + overlap,
                ),
            });
        }
        buckets.push(acc.map(|(b, _)| b).unwrap_or(PeakBucket::SILENT));
    }
    WaveformLevel {
        bucket_count: buckets.len(),
        frames_per_bucket: out_fpb,
        frames: span,
        buckets,
    }
}

fn coarsen(level: &WaveformLevel) -> WaveformLevel {
    let fpb = (level.frames_per_bucket * 2).max(1);
    let count = level.frames.div_ceil(fpb);
    let mut buckets = Vec::with_capacity(count);
    for i in 0..count {
        // Child indices covered by the new bucket.
        let first = i * 2;
        let second = first + 1;
        let a = level.buckets.get(first).copied();
        let b = level.buckets.get(second).copied();
        let size_of = |idx: usize| {
            let (s, e) = level.bucket_range(idx);
            e.saturating_sub(s)
        };
        buckets.push(match (a, b) {
            (Some(a), Some(b)) => PeakBucket::merge(a, b, size_of(first), size_of(second)),
            (Some(a), None) => a,
            _ => PeakBucket::SILENT,
        });
    }
    WaveformLevel {
        bucket_count: count,
        frames_per_bucket: fpb,
        frames: level.frames,
        buckets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(frames: usize) -> Vec<f32> {
        (0..frames).map(|i| i as f32 / frames as f32).collect()
    }

    #[test]
    fn buckets_cover_every_frame_exactly_once() {
        for frames in [0usize, 1, 7, 100, 1001] {
            for requested in [1usize, 3, 16, 999, 100_000] {
                let level = waveform_level(&[ramp(frames)], frames, requested);
                let covered: usize = (0..level.buckets.len())
                    .map(|i| {
                        let (s, e) = level.bucket_range(i);
                        e - s
                    })
                    .sum();
                assert_eq!(covered, frames, "frames={frames} requested={requested}");
                assert!(level.buckets.len() <= clamp_buckets(requested));
            }
        }
    }

    #[test]
    fn peak_and_minmax_track_the_signal() {
        let data = vec![0.0, 0.5, -0.8, 0.25, 0.0, -0.1, 0.9, 0.0];
        let level = waveform_level(&[data], 8, 2);
        assert_eq!(2, level.buckets.len());
        assert_eq!(4, level.frames_per_bucket);
        assert!((level.buckets[0].max - 0.5).abs() < 1e-6);
        assert!((level.buckets[0].min + 0.8).abs() < 1e-6);
        assert!((level.buckets[1].max - 0.9).abs() < 1e-6);
        assert!((level.buckets[1].min + 0.1).abs() < 1e-6);
    }

    #[test]
    fn stereo_envelope_takes_the_widest_extent() {
        let left = vec![0.1, 0.1, 0.1, 0.1];
        let right = vec![-0.7, 0.2, -0.3, 0.4];
        let level = waveform_level(&[left, right], 4, 1);
        assert!((level.buckets[0].min + 0.7).abs() < 1e-6);
        assert!((level.buckets[0].max - 0.4).abs() < 1e-6);
        assert!((level.buckets[0].peak - 0.7).abs() < 1e-6);
    }

    /// The pyramid must be an exact pair-merge: every coarser level equals a
    /// direct scan at that resolution. This is the whole cache/invalidation
    /// argument for zooming out without a second decode.
    #[test]
    fn pyramid_levels_match_a_direct_rescan() {
        let frames = 4096;
        let data: Vec<f32> = (0..frames)
            .map(|i| ((i as f32) * 0.01).sin() * (0.2 + (i as f32 / frames as f32)))
            .collect();
        let pyramid = waveform_pyramid(&[data.clone()], frames, 1024, 6);
        assert_eq!(6, pyramid.len());
        for level in &pyramid[1..] {
            let direct = waveform_level(&[data.clone()], frames, level.bucket_count);
            assert_eq!(direct.frames_per_bucket, level.frames_per_bucket);
            assert_eq!(direct.buckets.len(), level.buckets.len());
            for (i, (a, b)) in direct.buckets.iter().zip(level.buckets.iter()).enumerate() {
                assert!((a.min - b.min).abs() < 1e-6, "level {level:?} bucket {i} min");
                assert!((a.max - b.max).abs() < 1e-6, "bucket {i} max");
                assert!((a.peak - b.peak).abs() < 1e-6, "bucket {i} peak");
                assert!((a.rms - b.rms).abs() < 1e-5, "bucket {i} rms");
            }
        }
    }

    #[test]
    fn pyramid_stops_when_one_bucket_remains() {
        let pyramid = waveform_pyramid(&[ramp(64)], 64, 64, 10);
        assert!(pyramid.len() >= 1);
        assert_eq!(
            1,
            pyramid.last().expect("level").buckets.len(),
            "pyramid must terminate at a single bucket"
        );
    }

    #[test]
    fn empty_source_has_no_buckets() {
        let level = waveform_level(&[], 0, 100);
        assert!(level.is_empty());
        assert_eq!(0, level.frames_per_bucket);
    }

    #[test]
    fn sliced_fine_level_matches_a_direct_bucketing_of_the_same_range() {
        // A zoom window must produce the same envelope as decoding just that
        // window — that is the accuracy contract for native waveform peaks.
        let frames = 4096;
        let data = ramp(frames);
        let fine = waveform_level(&[data.clone()], frames, 1024);
        let (start, end) = (1234usize, 3210usize);
        let direct = waveform_level(&[data[start..end].to_vec()], end - start, 64);
        let sliced = slice_and_merge(&fine, start, end, 64);

        assert_eq!(sliced.frames, end - start);
        assert!(sliced.buckets.len() <= 64);
        assert_eq!(sliced.buckets.len(), direct.buckets.len());
        // One fine bucket (4 frames here) of boundary quantization is the
        // resolution the cache stores; accuracy is held to that granularity.
        let tolerance = fine.frames_per_bucket as f32 / frames as f32 + 1e-6;
        for (a, b) in sliced.buckets.iter().zip(direct.buckets.iter()) {
            assert!((a.min - b.min).abs() <= tolerance, "min {a:?} vs {b:?}");
            assert!((a.max - b.max).abs() <= tolerance, "max {a:?} vs {b:?}");
            assert!((a.peak - b.peak).abs() <= tolerance, "peak {a:?} vs {b:?}");
            assert!(a.rms >= 0.0 && a.rms <= 1.0);
        }
    }

    #[test]
    fn out_of_range_slice_returns_no_buckets() {
        let level = waveform_level(&[ramp(64)], 64, 8);
        assert!(slice_and_merge(&level, 10, 10, 8).is_empty());
        assert!(slice_and_merge(&level, 70, 90, 8).is_empty());
    }
}
