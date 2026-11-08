//! Continuous parameter mailbox (Batch 2B Stage C).
//!
//! One mailbox per session, shared between the control thread (producer —
//! IPC/`set_effect_param` call sites) and the session's render worker
//! (consumer — drained once per block boundary). Properties:
//!
//! * Bounded: holds at most `capacity` pending slots; on overflow the
//!   lowest-revision entry is dropped (oldest intent loses to newest).
//! * Coalescing: repeated updates for the same (clip, effect, param)
//!   collapse into a single pending entry — the newest revision wins.
//! * Ordered: every publish carries a monotonically increasing revision;
//!   a stale entry can never overwrite a newer one because replacement is
//!   unconditional on revision freshness.
//! * Never locks the audio callback: it is only touched by the control
//!   thread (enqueue) and the worker (drain), never by `fill_f32` /
//!   `write_samples`.
//!
//! The rack's persistent automation state is the single source of truth for
//! DSP parameter reads; the mailbox only *proposes* the static value of a
//! non-keyframed parameter, which the worker reconciles into the rack at a
//! block boundary (with per-parameter slewing where configured).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// One (clip, effect, param) slot in the mailbox.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ParamSlot {
    pub clip_id: String,
    pub effect_id: String,
    pub param: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingParam {
    pub revision: u64,
    pub value: f64,
}

/// Default pending-slot capacity (a generous upper bound on distinct
/// continuously-automated parameters; real sessions hold tens).
pub const DEFAULT_MAILBOX_CAPACITY: usize = 1024;

pub struct ParamMailbox {
    inner: Mutex<HashMap<ParamSlot, PendingParam>>,
    revision: AtomicU64,
    capacity: usize,
    /// Count of oldest-revision entries evicted by overflow (diagnostic).
    pub dropped_oldest: AtomicU64,
    /// Count of coalesced (same-slot) rewrites (diagnostic).
    pub coalesced: AtomicU64,
}

impl ParamMailbox {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(HashMap::with_capacity(64)),
            revision: AtomicU64::new(0),
            capacity: capacity.max(1),
            dropped_oldest: AtomicU64::new(0),
            coalesced: AtomicU64::new(0),
        }
    }

    /// Publish a new value for `slot`. Returns the revision this publish
    /// carries (freshness marker used for diagnostics/acceptance asserts).
    pub fn set(&self, slot: ParamSlot, value: f64) -> u64 {
        let rev = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        match g.get_mut(&slot) {
            Some(entry) => {
                // Coalesce same-slot publishes: newest revision supersedes.
                entry.value = value;
                entry.revision = rev;
                self.coalesced.fetch_add(1, Ordering::Relaxed);
            }
            None => {
                if g.len() >= self.capacity {
                    if let Some((oldest_key, _)) = g
                        .iter()
                        .min_by_key(|(_, e)| e.revision)
                        .map(|(k, e)| (k.clone(), e.revision))
                    {
                        g.remove(&oldest_key);
                        self.dropped_oldest.fetch_add(1, Ordering::Relaxed);
                    }
                }
                g.insert(slot, PendingParam { revision: rev, value });
            }
        }
        rev
    }

    /// Drain every pending slot (worker-side; called once per block).
    pub fn drain(&self) -> Vec<(ParamSlot, PendingParam)> {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.drain().collect()
    }

    /// Peek at the number of pending slots without disturbing them.
    pub fn pending_len(&self) -> usize {
        self.inner.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Most recent revision successfully published.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }
}

/// Continuous/structural capability table for the migrated effects.
///
/// | Effect | Continuous params | Structural | Stage D latency | Warm-up | Keyframe support | State preservation |
/// |---|---|---|---|---|---|---|
/// | multiband-compressor | crossovers, per-band threshold/ratio/attack/release/gain, mix, outputGainDb | per-band Solo/Bypass, band count | 0 | 0 | yes | per-band envelopes + LR crossovers persist |
/// | scientific-filter | cutoffHz, gainDb | family, mode, order, rippleDb (redesign) | 0 | 0 | yes | per-section biquad z-state persists |
/// | standalone-filter | cutoffHz, q, gainDb, mix | mode, slopeDb | 0 | 0 | yes | cascade biquads persist |
/// | tube-compressor | thresholdDb, ratio, attackMs, releaseMs, outputDb | — | 0 | 0 | yes | MS/Env/slow persist |
/// | loudness-normalize | targetLufs, truePeakCeiling | __measuredLufs | 2.5 ms (Limiter) | limiter warm-up (~120 f) | static | persistent streaming limiter |
/// | speech-focus | amount, clarity, backgroundSuppression | — | 0 | per-128-block (by design) | yes | biquads rebuilt per internal 128 f; compressor state persists |
/// | fft-filter | lowGainDb, midGainDb, highGainDb, mix | window/hop (fixed) | 1024 f + 256 absorbed by P+HOP pipeline | STFT window fill | yes | STFT overlap/history persists |
/// | dereverb | reductionDb, rt60, mix | — | 1024 f | PSD history warm-up | yes | STFT + estimate history persists |
/// | noise-reduction | (not migrated — fallback) | all | n/a | n/a | no (fallback) | see report |
/// | de-click | (not migrated — fallback) | all | n/a | n/a | no (fallback) | see report |
/// | pitch-shift / time-stretch | (not migrated) | all | n/a | n/a | no (fallback) | see report |
/// | delay, chorus, flanger, phaser, limiter, reverb | see Stage C table | | reverb 1024 f / limiter lookahead | | | delay lines, LFO phase, convolution state persist |
///
/// Keyframe lanes always own their parameter when present (mailbox never
/// overrides). Migrated-effect persistent state is never rebuilt on mailbox
/// writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamCap {
    /// Live-apply at the next block boundary with slewing.
    Continuous,
    /// Static/structural — stays on the 2A rebuild/fallback path.
    Structural,
}

/// Continuous-parameter whitelist for all migrated effects (Stage C priority
/// effects + Stage D). Anything not listed here is Structural (topology,
/// build-time constants, measurement injection, or whole-buffer-only DSP).
pub fn param_capability(effect_kind: &str, param: &str) -> ParamCap {
    match effect_kind {
        "parametric-eq" | "bass-treble" => match param {
            "hpfFreq" | "hpfQ" => ParamCap::Continuous,
            "lowShelfFreq" | "lowShelfGain" | "lowShelfQ" => ParamCap::Continuous,
            "highShelfFreq" | "highShelfGain" | "highShelfQ" => ParamCap::Continuous,
            "band1Freq" | "band1Gain" | "band1Q" => ParamCap::Continuous,
            "band2Freq" | "band2Gain" | "band2Q" => ParamCap::Continuous,
            "band3Freq" | "band3Gain" | "band3Q" => ParamCap::Continuous,
            "band4Freq" | "band4Gain" | "band4Q" => ParamCap::Continuous,
            "bassFreq" | "bassGain" | "trebleFreq" | "trebleGain" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "graphic-eq" => match param {
            "masterGainDb" => ParamCap::Continuous,
            // 31-band dynamic gains (b0..b30)
            _ if is_band_key(param) => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "compressor" => match param {
            "thresholdDb" | "ratio" | "attackMs" | "releaseMs" | "kneeDb" | "makeupGainDb"
            | "inputGainDb" | "mix" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "limiter" => match param {
            "ceilingDb" | "thresholdDb" | "releaseMs" | "outputGainDb" => ParamCap::Continuous,
            _ => ParamCap::Structural, // lookaheadMs changes ring buffer geometry
        },
        "reverb" => match param {
            "wetPct" | "dryPct" => ParamCap::Continuous,
            _ => ParamCap::Structural, // roomSize/decay/damping/preDelay build the IR
        },
        "delay" => match param {
            "timeMs" | "feedbackPct" | "wetPct" | "dryPct" | "mixPct" | "lowCutHz" | "highCutHz" => {
                ParamCap::Continuous
            }
            _ => ParamCap::Structural, // pingPong (routing topology)
        },
        "chorus" => match param {
            "rateHz" | "mixPct" => ParamCap::Continuous,
            _ => ParamCap::Structural, // depthPct/spreadMs/waveform (modulation construction)
        },
        "flanger" => match param {
            "rateHz" | "depthPct" | "mixPct" | "feedbackPct" => ParamCap::Continuous,
            _ => ParamCap::Structural, // phaseDeg/waveform
        },
        "phaser" => match param {
            "rateHz" | "depthPct" | "mixPct" | "feedbackPct" => ParamCap::Continuous,
            _ => ParamCap::Structural, // stages/centerHz/spread (all-pass sweep topology)
        },
        // ── Stage D: migrated persistent streaming backends ────────────────
        "multiband-compressor" => match param {
            // Crossovers re-coefficient biquads per block; z-state persists.
            "crossoverLowHz" | "crossoverMidLowHz" | "crossoverMidHighHz" => ParamCap::Continuous,
            "lowThresholdDb" | "lowRatio" | "lowAttackMs" | "lowReleaseMs" | "lowGainDb" => {
                ParamCap::Continuous
            }
            "midLowThresholdDb" | "midLowRatio" | "midLowAttackMs" | "midLowReleaseMs"
            | "midLowGainDb" => ParamCap::Continuous,
            "midHighThresholdDb" | "midHighRatio" | "midHighAttackMs" | "midHighReleaseMs"
            | "midHighGainDb" => ParamCap::Continuous,
            "highThresholdDb" | "highRatio" | "highAttackMs" | "highReleaseMs" | "highGainDb" => {
                ParamCap::Continuous
            }
            "mix" | "outputGainDb" => ParamCap::Continuous,
            _ => ParamCap::Structural, // per-band Solo/Bypass, band count
        },
        "scientific-filter" => match param {
            // cutoffHz re-coefficients sections; z-state persists per section.
            "cutoffHz" | "gainDb" => ParamCap::Continuous,
            _ => ParamCap::Structural, // family/mode (redesign), order/ripple (redesign)
        },
        "standalone-filter" => match param {
            "cutoffHz" | "q" | "gainDb" | "mix" => ParamCap::Continuous,
            _ => ParamCap::Structural, // mode (redesign), slopeDb (single/dual stage)
        },
        "tube-compressor" => match param {
            "thresholdDb" | "ratio" | "attackMs" | "releaseMs" | "outputDb" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "loudness-normalize" => match param {
            "targetLufs" | "truePeakCeiling" => ParamCap::Continuous,
            _ => ParamCap::Structural, // __measuredLufs (measurement injection, structural)
        },
        "speech-focus" => match param {
            "amount" | "clarity" | "backgroundSuppression" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "fft-filter" => match param {
            "lowGainDb" | "midGainDb" | "highGainDb" | "mix" => ParamCap::Continuous,
            _ => ParamCap::Structural, // implicit window/hop (fixed by design)
        },
        "dereverb" => match param {
            "reductionDb" | "rt60" | "mix" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        // De-click, noise-reduction, pitch-shift: whole-buffer-only DSP —
        // every parameter is Structural (fallback path).
        _ => ParamCap::Structural,
    }
}

/// `b0`..`b30` (31-band graphic EQ).
fn is_band_key(param: &str) -> bool {
    if !(param.len() >= 2 && param.len() <= 3) {
        return false;
    }
    let (prefix, digits) = param.split_at(1);
    prefix == "b"
        && digits.chars().all(|c| c.is_ascii_digit())
        && digits.parse::<u8>().map(|n| n <= 30).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_drain_roundtrip_preserves_values_and_revision_order() {
        let mb = ParamMailbox::new(16);
        let rev1 = mb.set(
            ParamSlot { clip_id: "c1".into(), effect_id: "e1".into(), param: "gainDb".into() },
            3.0,
        );
        let rev2 = mb.set(
            ParamSlot { clip_id: "c1".into(), effect_id: "e1".into(), param: "gainDb".into() },
            6.0,
        );
        // Coalesced to one slot holding the newest value.
        assert_eq!(mb.pending_len(), 1);
        let got = mb.drain();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1.value, 6.0);
        assert!(got[0].1.revision == rev2 && rev2 > rev1);
        assert_eq!(mb.pending_len(), 0);
    }

    #[test]
    fn overflow_evicts_lowest_revision() {
        let mb = ParamMailbox::new(2);
        let slot = |p: &str| ParamSlot {
            clip_id: "c1".into(),
            effect_id: "e1".into(),
            param: p.into(),
        };
        mb.set(slot("a"), 1.0);
        mb.set(slot("b"), 2.0);
        mb.set(slot("c"), 3.0); // evicts "a" (lowest revision)
        assert_eq!(mb.pending_len(), 2);
        let keys: Vec<String> = mb.drain().into_iter().map(|(k, _)| k.param).collect();
        assert!(keys.contains(&"b".to_string()) && keys.contains(&"c".to_string()));
        assert!(!keys.contains(&"a".to_string()));
    }

    #[test]
    fn freshness_marker_monotonically_increases() {
        let mb = ParamMailbox::new(16);
        let r1 = mb.revision();
        mb.set(
            ParamSlot { clip_id: "c1".into(), effect_id: "e1".into(), param: "x".into() },
            1.0,
        );
        assert!(mb.revision() > r1);
    }

    #[test]
    fn capability_table_holds() {
        assert_eq!(param_capability("limiter", "ceilingDb"), ParamCap::Continuous);
        assert_eq!(param_capability("limiter", "lookaheadMs"), ParamCap::Structural);
        assert_eq!(param_capability("reverb", "wetPct"), ParamCap::Continuous);
        assert_eq!(param_capability("reverb", "decaySec"), ParamCap::Structural);
        assert_eq!(param_capability("parametric-eq", "band2Gain"), ParamCap::Continuous);
        assert_eq!(param_capability("parametric-eq", "band2Enable"), ParamCap::Structural);
        assert_eq!(param_capability("graphic-eq", "b17"), ParamCap::Continuous);
        assert_eq!(param_capability("graphic-eq", "b31"), ParamCap::Structural);
        assert_eq!(param_capability("chorus", "rateHz"), ParamCap::Continuous);
        assert_eq!(param_capability("chorus", "depthPct"), ParamCap::Structural);
        assert_eq!(param_capability("delay", "timeMs"), ParamCap::Continuous);
        assert_eq!(param_capability("delay", "pingPong"), ParamCap::Structural);
        assert_eq!(param_capability("flanger", "depthPct"), ParamCap::Continuous);
        assert_eq!(param_capability("phaser", "stages"), ParamCap::Structural);
        assert_eq!(param_capability("compressor", "ratio"), ParamCap::Continuous);
        assert_eq!(param_capability("compressor", "linked"), ParamCap::Structural);
        assert_eq!(param_capability("unknown-kind", "wetPct"), ParamCap::Structural);
        // Stage D migrated backends
        assert_eq!(param_capability("multiband-compressor", "lowThresholdDb"), ParamCap::Continuous);
        assert_eq!(param_capability("multiband-compressor", "midHighGainDb"), ParamCap::Continuous);
        assert_eq!(param_capability("multiband-compressor", "lowSolo"), ParamCap::Structural);
        assert_eq!(param_capability("scientific-filter", "cutoffHz"), ParamCap::Continuous);
        assert_eq!(param_capability("scientific-filter", "order"), ParamCap::Structural);
        assert_eq!(param_capability("standalone-filter", "q"), ParamCap::Continuous);
        assert_eq!(param_capability("standalone-filter", "mode"), ParamCap::Structural);
        assert_eq!(param_capability("tube-compressor", "ratio"), ParamCap::Continuous);
        assert_eq!(param_capability("loudness-normalize", "targetLufs"), ParamCap::Continuous);
        assert_eq!(param_capability("speech-focus", "amount"), ParamCap::Continuous);
        assert_eq!(param_capability("fft-filter", "highGainDb"), ParamCap::Continuous);
        assert_eq!(param_capability("dereverb", "reductionDb"), ParamCap::Continuous);
        assert_eq!(param_capability("dereverb", "rt60"), ParamCap::Continuous);
        // Not migrated — whole-buffer-only
        assert_eq!(param_capability("noise-reduction", "amountDb"), ParamCap::Structural);
        assert_eq!(param_capability("de-click", "maxClickMs"), ParamCap::Structural);
        assert_eq!(param_capability("pitch-shift", "semitones"), ParamCap::Structural);
    }
}
