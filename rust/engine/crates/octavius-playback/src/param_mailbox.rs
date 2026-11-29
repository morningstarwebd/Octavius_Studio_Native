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
    /// Count of publishes dropped because their revision was older than the
    /// slot's pending entry (out-of-order publish between two control
    /// threads — the older one loses).
    pub dropped_stale: AtomicU64,
    /// Count of non-finite values rejected at publish time (never reach the
    /// rack — keeps NaN/inf out of the DSP forever).
    pub dropped_nonfinite: AtomicU64,
    /// Shadow of the LATEST published value per slot. Never drained; used by
    /// the worker to re-seed a freshly adopted rack with the user's latest
    /// gesture — otherwise an adoption can revert a mailbox edit that raced
    /// the render (the pending map was already drained into the old rack).
    latest: Mutex<HashMap<ParamSlot, f64>>,
}

impl ParamMailbox {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(HashMap::with_capacity(64)),
            revision: AtomicU64::new(0),
            capacity: capacity.max(1),
            dropped_oldest: AtomicU64::new(0),
            coalesced: AtomicU64::new(0),
            dropped_stale: AtomicU64::new(0),
            dropped_nonfinite: AtomicU64::new(0),
            latest: Mutex::new(HashMap::with_capacity(64)),
        }
    }

    /// Publish a new value for `slot`. Returns the revision this publish
    /// carries (freshness marker used for diagnostics/acceptance asserts).
    /// Non-finite values are rejected: nothing is stored and the current
    /// revision is returned unchanged. A publish is NEVER allowed to
    /// overwrite a newer pending entry for the same slot.
    pub fn set(&self, slot: ParamSlot, value: f64) -> u64 {
        if !value.is_finite() {
            self.dropped_nonfinite.fetch_add(1, Ordering::Relaxed);
            return self.revision.load(Ordering::Acquire);
        }
        let rev = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        match g.get_mut(&slot) {
            Some(entry) => {
                // Out-of-order publish guard: a revision may arrive at the
                // lock after a newer one already landed. The newer pending
                // entry wins; the older publish is dropped (never applied).
                if entry.revision > rev {
                    self.dropped_stale.fetch_add(1, Ordering::Relaxed);
                    return rev;
                }
                // Coalesce same-slot publishes: newest revision supersedes.
                entry.value = value;
                entry.revision = rev;
                self.coalesced.fetch_add(1, Ordering::Relaxed);
                drop(g);
                self.record_latest(&slot, value);
                return rev;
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
                g.insert(slot.clone(), PendingParam { revision: rev, value });
                drop(g);
                self.record_latest(&slot, value);
            }
        }
        rev
    }

    fn record_latest(&self, slot: &ParamSlot, value: f64) {
        let mut g = match self.latest.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if g.len() >= self.capacity {
            // Bounded shadow: drop an arbitrary (oldest-loaded) entry; an
            // eviction loses the re-seed for one param until its next edit.
            if let Some(k) = g.keys().next().cloned() {
                g.remove(&k);
            }
        }
        g.insert(slot.clone(), value);
    }

    /// Snapshot of the LATEST published values for one clip (never drains
    /// anything). Used by the worker to re-seed a freshly adopted rack with
    /// the user's latest gesture, closing the Lane A × Lane B race.
    pub fn latest_for_clip(&self, clip_id: &str) -> Vec<(ParamSlot, f64)> {
        let g = match self.latest.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.iter()
            .filter(|(s, _)| s.clip_id == clip_id)
            .map(|(s, v)| (s.clone(), *v))
            .collect()
    }

    /// Drain every pending slot (worker-side; called once per block).
    pub fn drain(&self) -> Vec<(ParamSlot, PendingParam)> {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.drain().collect()
    }

    /// Test-only: publish with an explicit (possibly stale) revision,
    /// reproducing the two-control-thread interleaving where the older
    /// revision lands at the lock after the newer one.
    #[cfg(test)]
    pub(crate) fn set_with_forced_revision(&self, slot: &ParamSlot, value: f64, rev: u64) {
        if !value.is_finite() {
            self.dropped_nonfinite.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        match g.get_mut(slot) {
            Some(entry) => {
                if entry.revision > rev {
                    self.dropped_stale.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                entry.value = value;
                entry.revision = rev;

                self.coalesced.fetch_add(1, Ordering::Relaxed);
            }
            None => {
                g.insert(slot.clone(), PendingParam { revision: rev, value });
            }
        }
    }

    /// Drain at most `limit` pending slots (worker-side; called once per
    /// block). The remaining slots stay pending for the next block. Used to
    /// bound per-block mailbox work — a burst of >64 edits drains over the
    /// following blocks instead of hogging one boundary (they were coalesced
    /// per slot on publish anyway).
    pub fn drain_capped(&self, limit: usize) -> Vec<(ParamSlot, PendingParam)> {
        let limit = limit.max(1);
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if g.len() <= limit {
            return g.drain().collect();
        }
        // Take an arbitrary subset (HashMap order) — every slot drains within
        // the next ceil(pending / limit) blocks; order does not matter.
        let keys: Vec<ParamSlot> = g.keys().take(limit).cloned().collect();
        keys.into_iter()
            .map(|k| (k.clone(), g.remove(&k).expect("key collected from the map")))
            .collect()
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
/// | amplify-gain | gainDb, leftGainDb, rightGainDb, channelLink | — | 0 | 0 | static | stateless gain stage |
/// | noise-gate / expander / gate-expander | thresholdDb, rangeDb, attackMs, releaseMs, holdMs, hysteresisDb, ratio | — | 0 | per-ms | yes | env/hold state persists |
/// | de-esser | freqHz, thresholdDb, reductionDb, attackMs, releaseMs | bandwidthOct (silent without freq change) | 0 | per-block | yes | detector biquads + env persist |
/// | de-hum | reductionDb | baseFreq, harmonics, notchQ (topology) | 0 | IIR notch chain | static | notches persist; blend is per-block |
/// | channel-mixer | leftFromLeftPct, leftFromRightPct, rightFromLeftPct, rightFromRightPct, invertLeft, invertRight | — | 0 | 0 | yes | stateless routing |
/// | stereo-tools | monoFold, swapChannels, invertPhaseL, invertPhaseR, widthPct, pan | — | 0 | 0 | yes | M/S math per block, no state |
/// | audio-saturation | drive, bias, toneHz, mixPct, outputGainDb | mode (waveshaper topology) | 0 | 0 | static | tone Biquad z-state persists |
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
        // ── Gain-class & dynamics scalars (2026-11-10 enumeration) ────────
        // Scalar coefficients recomputed per block, persistent envelope/z
        // state, no topology rebuild — same class as the compressor entry.
        "amplify-gain" => match param {
            "gainDb" | "leftGainDb" | "rightGainDb" | "channelLink" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "noise-gate" | "expander" | "gate-expander" => match param {
            "thresholdDb" | "rangeDb" | "attackMs" | "releaseMs" | "holdMs" | "hysteresisDb" | "ratio" => {
                ParamCap::Continuous
            }
            _ => ParamCap::Structural,
        },
        "de-esser" => match param {
            // freqHz re-coeffs the detector banks (z-state persists per src).
            // bandwidthOct re-coeffs ONLY when freq moves in the current
            // backend — a bandwidth-only edit would be swallowed silently.
            "freqHz" | "thresholdDb" | "reductionDb" | "attackMs" | "releaseMs" => {
                ParamCap::Continuous
            }
            _ => ParamCap::Structural, // bandwidthOct (silent dead edit), redesign params
        },
        "de-hum" => match param {
            // Only reductionDb touches the per-block blend; the notch chain is
            // built at construction (baseFreq/harmonics/notchQ are topology).
            "reductionDb" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "channel-mixer" => match param {
            "leftFromLeftPct" | "leftFromRightPct" | "rightFromLeftPct" | "rightFromRightPct"
            | "invertLeft" | "invertRight" => ParamCap::Continuous,
            _ => ParamCap::Structural,
        },
        "stereo-tools" => match param {
            "monoFold" | "swapChannels" | "invertPhaseL" | "invertPhaseR" | "widthPct" | "pan" => {
                ParamCap::Continuous
            }
            _ => ParamCap::Structural,
        },
        "audio-saturation" => match param {
            // toneHz re-coeffs the persistent tone Biquad; mixPct/outGain are
            // per-block scalars; drive/bias are per-call scalars (d, bias).
            "drive" | "bias" | "toneHz" | "mixPct" | "outputGainDb" => ParamCap::Continuous,
            _ => ParamCap::Structural, // mode (waveshaper topology)
        },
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
            // `timeMs` is NOT Continuous: a linear slew over the delay line is
            // a pitch-shifter, and the mailbox has no jump+crossfade class
            // for distance params yet. Structural until the jump class lands
            // (the fallback-swap machinery is the future carrier — see
            // row `delay.timeMs` in docs/40_ARCHITECTURE_SURVEYS/system_INFO/audio/AUDIO_PARAM_CLASSIFICATION.md).
            "feedbackPct" | "wetPct" | "dryPct" | "mixPct" | "lowCutHz" | "highCutHz" => {
                ParamCap::Continuous
            }
            _ => ParamCap::Structural, // timeMs (see above), pingPong (routing topology)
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
    fn nonfinite_values_are_rejected_and_counted() {
        let mb = ParamMailbox::new(16);
        let slot = || ParamSlot { clip_id: "c".into(), effect_id: "e".into(), param: "x".into() };
        let rev_before = mb.revision();
        mb.set(slot(), f64::NAN);
        mb.set(slot(), f64::INFINITY);
        mb.set(slot(), f64::NEG_INFINITY);
        assert_eq!(mb.pending_len(), 0);
        assert_eq!(mb.revision(), rev_before, "non-finite publish must not advance the revision");
        assert_eq!(mb.dropped_nonfinite.load(std::sync::atomic::Ordering::Relaxed), 3);
    }

    #[test]
    fn out_of_order_publish_cannot_overwrite_newer_entry() {
        // Reproduce the two-control-thread interleaving: slot published with
        // rev 6 first (newer), then rev 5 lands late (older). The older
        // publish must be dropped, not overwrite the newer one.
        let mb = ParamMailbox::new(16);
        let slot = ParamSlot { clip_id: "c".into(), effect_id: "e".into(), param: "x".into() };
        let r6 = mb.set(slot.clone(), 2.0); // newest real publish
        assert_eq!(r6, 1);
        mb.set_with_forced_revision(&slot, 1.0, 0); // older publish lands late
        let got = mb.drain();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1.value, 2.0, "stale publish must not clobber the newer pending entry");
        assert_eq!(mb.dropped_stale.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn drain_capped_leaves_remainder_pending() {
        let mb = ParamMailbox::new(256);
        for i in 0..100 {
            mb.set(
                ParamSlot { clip_id: "c".into(), effect_id: "e".into(), param: format!("p{i}") },
                i as f64,
            );
        }
        let first = mb.drain_capped(64);
        assert_eq!(first.len(), 64);
        assert_eq!(mb.pending_len(), 36);
        let second = mb.drain_capped(64);
        assert_eq!(second.len(), 36);
        assert_eq!(mb.pending_len(), 0);
    }

    #[test]
    fn freshness_marker_monotonically_increases() {
        let mb = ParamMailbox::new(16);
        let r1 = mb.revision();
        let slot = ParamSlot { clip_id: "c1".into(), effect_id: "e1".into(), param: "gainDb".into() };
        mb.set(slot.clone(), 1.0);
        mb.set(slot.clone(), 2.0);
        assert!(mb.revision() > r1);
        // Latest-value shadow survives drain and keeps the coalesced winner.
        assert_eq!(mb.latest_for_clip("c1").len(), 1);
        assert_eq!(mb.latest_for_clip("c1")[0].1, 2.0);
        let _ = mb.drain();
        assert_eq!(
            mb.latest_for_clip("c1")[0].1,
            2.0,
            "latest shadow is not drained with the pending map"
        );
        // A stale forced revision never reaches the shadow.
        mb.set_with_forced_revision(&slot, 5.0, 0);
        assert_eq!(mb.latest_for_clip("c1")[0].1, 2.0);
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
        // timeMs went Structural in 2026-11-10 (no mailbox jump class).
        // See AUDIO_PARAM_CLASSIFICATION.md §10 and the TODO at the whitelist.
        assert_eq!(param_capability("delay", "timeMs"), ParamCap::Structural);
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
        // ── 2026-11-10 enumeration: gain-class & dynamics scalars ───────
        assert_eq!(param_capability("amplify-gain", "gainDb"), ParamCap::Continuous);
        assert_eq!(param_capability("amplify-gain", "leftGainDb"), ParamCap::Continuous);
        assert_eq!(param_capability("amplify-gain", "rightGainDb"), ParamCap::Continuous);
        assert_eq!(param_capability("amplify-gain", "channelLink"), ParamCap::Continuous);
        // measurement-injected gains are build-time — Structural
        assert_eq!(param_capability("normalize", "targetPeakDb"), ParamCap::Structural);
        assert_eq!(param_capability("normalize", "__measuredPeakDb"), ParamCap::Structural);
        assert_eq!(param_capability("noise-gate", "thresholdDb"), ParamCap::Continuous);
        assert_eq!(param_capability("expander", "rangeDb"), ParamCap::Continuous);
        assert_eq!(param_capability("gate-expander", "holdMs"), ParamCap::Continuous);
        assert_eq!(param_capability("gate-expander", "hysteresisDb"), ParamCap::Continuous);
        assert_eq!(param_capability("de-esser", "freqHz"), ParamCap::Continuous);
        assert_eq!(param_capability("de-esser", "reductionDb"), ParamCap::Continuous);
        // bandwidth change without freq change is swallowed silently — Structural
        assert_eq!(param_capability("de-esser", "bandwidthOct"), ParamCap::Structural);
        assert_eq!(param_capability("de-hum", "reductionDb"), ParamCap::Continuous);
        assert_eq!(param_capability("de-hum", "baseFreq"), ParamCap::Structural);
        assert_eq!(param_capability("channel-mixer", "leftFromRightPct"), ParamCap::Continuous);
        assert_eq!(param_capability("channel-mixer", "invertLeft"), ParamCap::Continuous);
        assert_eq!(param_capability("stereo-tools", "widthPct"), ParamCap::Continuous);
        assert_eq!(param_capability("stereo-tools", "swapChannels"), ParamCap::Continuous);
        assert_eq!(param_capability("audio-saturation", "drive"), ParamCap::Continuous);
        assert_eq!(param_capability("audio-saturation", "toneHz"), ParamCap::Continuous);
        assert_eq!(param_capability("audio-saturation", "outputGainDb"), ParamCap::Continuous);
        // mode is the waveshaper topology — Structural
        assert_eq!(param_capability("audio-saturation", "mode"), ParamCap::Structural);
        assert_eq!(param_capability("delay", "feedbackPct"), ParamCap::Continuous);
    }

    #[test]
    fn keyed_mailbox_coalesces_bounds_capacity_and_clears_on_epoch_advance() {
        let mb: KeyedMailbox<String, i32> = KeyedMailbox::new(2);
        let e0 = mb.epoch();
        mb.set("a".into(), 1, e0);
        mb.set("a".into(), 2, e0);
        mb.set("b".into(), 10, e0);
        // Saturation: inserting "c" evicts oldest ("a")
        mb.set("c".into(), 20, e0);
        assert_eq!(mb.len(), 2);
        assert_eq!(mb.coalesced.load(Ordering::Relaxed), 1);
        assert_eq!(mb.dropped_oldest.load(Ordering::Relaxed), 1);

        // Stale epoch publish is rejected
        assert!(!mb.set("d".into(), 30, e0 + 1));

        let drained = mb.drain_capped(8);
        assert_eq!(drained.len(), 2);
        assert_eq!(mb.len(), 0);

        mb.set("x".into(), 99, e0);
        mb.advance_epoch();
        assert_eq!(mb.len(), 0);
        assert!(!mb.set("y".into(), 100, e0));
    }
}

/// Generalized bounded, epoch-fenced, latest-value mailbox for keyed updates
/// (reusable across non-f64 parameter/command payloads).
pub struct KeyedMailbox<K, V>
where
    K: Eq + std::hash::Hash + Clone,
{
    inner: Mutex<HashMap<K, (u64, V)>>,
    revision: AtomicU64,
    epoch: AtomicU64,
    capacity: usize,
    pub dropped_oldest: AtomicU64,
    pub coalesced: AtomicU64,
    pub dropped_stale_epoch: AtomicU64,
}

impl<K, V> KeyedMailbox<K, V>
where
    K: Eq + std::hash::Hash + Clone,
{
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(HashMap::with_capacity(capacity.min(64))),
            revision: AtomicU64::new(0),
            epoch: AtomicU64::new(0),
            capacity: capacity.max(1),
            dropped_oldest: AtomicU64::new(0),
            coalesced: AtomicU64::new(0),
            dropped_stale_epoch: AtomicU64::new(0),
        }
    }

    pub fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }

    pub fn advance_epoch(&self) -> u64 {
        let next = self.epoch.fetch_add(1, Ordering::AcqRel) + 1;
        if let Ok(mut g) = self.inner.lock() {
            g.clear();
        }
        next
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn set(&self, key: K, value: V, expected_epoch: u64) -> bool {
        if expected_epoch != self.epoch.load(Ordering::Acquire) {
            self.dropped_stale_epoch.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let rev = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if expected_epoch != self.epoch.load(Ordering::Acquire) {
            self.dropped_stale_epoch.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        if let Some(slot) = g.get_mut(&key) {
            *slot = (rev, value);
            self.coalesced.fetch_add(1, Ordering::Relaxed);
            return true;
        }
        if g.len() >= self.capacity {
            if let Some(oldest_key) = g
                .iter()
                .min_by_key(|(_, (r, _))| *r)
                .map(|(k, _)| k.clone())
            {
                g.remove(&oldest_key);
                self.dropped_oldest.fetch_add(1, Ordering::Relaxed);
            }
        }
        g.insert(key, (rev, value));
        true
    }

    pub fn drain_capped(&self, limit: usize) -> Vec<(K, V)> {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if g.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut items: Vec<(K, u64, V)> = g.drain().map(|(k, (r, v))| (k, r, v)).collect();
        items.sort_by_key(|(_, r, _)| *r);
        if items.len() > limit {
            let overflow = items.split_off(limit);
            for (k, r, v) in overflow {
                g.insert(k, (r, v));
            }
        }
        items.into_iter().map(|(k, _, v)| (k, v)).collect()
    }
}
