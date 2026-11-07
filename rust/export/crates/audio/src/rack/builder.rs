use super::dynamics::*;
use super::modulation_and_filters::*;
use super::restoration::*;
use super::time_effects::*;
use super::types::*;
use crate::dsp::{db_to_gain, Biquad, BiquadType};

pub struct Rack {
    /// Stages paired with their automation (index-aligned by construction)
    /// plus a diagnostic label (`"kind (effect id)"`) for hard-fail messages.
    pub stages: Vec<(Box<dyn Stage>, EffectAutomation, String)>,
}

impl Rack {
    pub fn latency_samples(&self, sr: f64) -> usize {
        self.stages
            .iter()
            .map(|(s, _, _)| s.latency_samples(sr))
            .sum()
    }
    pub fn tail_seconds(&self, sr: f64) -> f64 {
        self.stages
            .iter()
            .map(|(s, a, _)| s.tail_seconds(a))
            .fold(0.0f64, f64::max)
            .max(0.0)
            .max({
                // silence unused-sr lint when no stage uses it
                let _ = sr;
                0.0
            })
    }
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
    }
    /// Phase 1 hardening (reviewer contract): a stage that emits non-finite
    /// samples is FAULTY. The export FAILS LOUDLY (Err) instead of rendering
    /// poisoned audio — NaN latches downstream would otherwise produce
    /// permanently silent/corrupt files. Mirrors the preview's quarantine:
    /// preview keeps audio flowing with a UI banner; export produces NO FILE.
    pub fn process(&mut self, buf: &mut StereoBuf, sr: f64) -> Result<(), String> {
        for (idx, (stage, auto, label)) in self.stages.iter_mut().enumerate() {
            stage.process(buf, sr, auto);
            if buf.l.iter().any(|v| !v.is_finite()) || buf.r.iter().any(|v| !v.is_finite()) {
                return Err(format!(
                    "audio rack stage #{} ({label}) produced non-finite samples; \
                     export refused rather than rendering corrupt audio",
                    idx + 1
                ));
            }
        }
        Ok(())
    }
}

/// Whether [`build_rack`] has a native implementation for `kind`.
///
/// One clip can carry effects from BOTH domains — a video clip's visual
/// effects live beside any audio effects on its embedded sound. The audio
/// mixer uses this to keep the audio kinds and drop the visual ones instead
/// of hard-failing the mix. Keep the list aligned with `build_rack`.
pub fn is_supported_kind(kind: &str) -> bool {
    matches!(
        kind,
        "amplify-gain"
            | "normalize"
            | "loudness-normalize"
            | "bass-treble"
            | "parametric-eq"
            | "compressor"
            | "limiter"
            | "noise-gate"
            | "expander"
            | "gate-expander"
            | "de-esser"
            | "de-hum"
            | "noise-reduction"
            | "pitch-shift"
            | "de-click"
            | "delay"
            | "chorus"
            | "flanger"
            | "phaser"
            | "graphic-eq"
            | "multitap-delay"
            | "analog-delay"
            | "tube-compressor"
            | "channel-mixer"
            | "reverb"
            | "stereo-tools"
            | "speech-focus"
            | "audio-saturation"
    )
}

/// Build the processing rack for one clip. Effects run in clip order.
/// `auto_for` supplies the per-effect automation (from keyframesByClip).
/// Measurement-driven effects (normalize / loudness-normalize) read their
/// measured values from `__measuredPeakDb`/`__measuredLufs` params — the
/// caller injects them exactly like the TS host does.
///
/// HARD FAIL rule (contract §58 / reviewer lock): an effect kind with no
/// native implementation is an ERROR, never a silent skip — exporting
/// something different from what the user edited must be impossible.
/// (Preflight rejects non-whitelisted kinds earlier; this is the last line.)
pub fn build_rack(
    effects: &[ner_protocol::snapshot::Effect],
    clip_id: &str,
    auto_for: &dyn Fn(&ner_protocol::snapshot::Effect) -> EffectAutomation,
) -> Result<Rack, String> {
    let mut stages: Vec<(Box<dyn Stage>, EffectAutomation, String)> = Vec::new();

    for effect in effects {
        if !effect.enabled {
            continue;
        }
        let params = &effect.params;
        let auto = auto_for(effect);
        let label = format!("{} (effect {})", effect.kind, effect.id);
        let stage: Box<dyn Stage> = match effect.kind.as_str() {
            "amplify-gain" => {
                let linked = pb(params, "channelLink", true);
                Box::new(Gain { linked })
            }
            "normalize" => {
                let target = pj(params, "targetPeakDb", -1.0);
                let max_boost = pj(params, "maxBoostDb", 24.0);
                let max_cut = pj(params, "maxCutDb", 36.0);
                let linked = pb(params, "normalizeChannelsTogether", true);
                let gain_for = |measured: f64| {
                    let raw = target - measured;
                    db_to_gain(raw.clamp(-max_cut, max_boost))
                };
                if linked {
                    let g = gain_for(pj(params, "__measuredPeakDb", -6.0));
                    Box::new(Normalize { gain_l: g, gain_r: g })
                } else {
                    // Unlinked: independent per-channel gains (TS parity).
                    // Measurement injection supplies per-channel peaks in
                    // the session path; export injection does too. Missing
                    // per-channel values fall back to the linked measurement.
                    let linked_meas = pj(params, "__measuredPeakDb", -6.0);
                    let gl = gain_for(pj(params, "__measuredPeakL", linked_meas));
                    let gr = gain_for(pj(params, "__measuredPeakR", linked_meas));
                    Box::new(Normalize { gain_l: gl, gain_r: gr })
                }
            }
            "loudness-normalize" => {
                let measured = pj(params, "__measuredLufs", -18.0);
                Box::new(LoudnessNormalize {
                    measured_lufs: measured,
                })
            }
            "bass-treble" => Box::new(EqCascade {
                bands: vec![
                    eq_band(
                        BiquadType::LowShelf,
                        "bassFreq",
                        "bassGain",
                        120.0,
                        pj(params, "bassGain", 0.0),
                        0.707,
                    ),
                    eq_band(
                        BiquadType::HighShelf,
                        "trebleFreq",
                        "trebleGain",
                        8000.0,
                        pj(params, "trebleGain", 0.0),
                        0.707,
                    ),
                ],
            }),
            "parametric-eq" => {
                let mut bands: Vec<EqBand> = Vec::new();
                if pb(params, "hpfEnable", true) {
                    bands.push(EqBand {
                        ty: BiquadType::HighPass,
                        param_freq: "hpfFreq".into(),
                        param_gain: String::new(),
                        param_q: "hpfQ".into(),
                        default_freq: pj(params, "hpfFreq", 80.0),
                        default_gain: 0.0,
                        default_q: pj(params, "hpfQ", 0.7),
                        gain_is_db_param: false,
                        filter: Biquad::new(
                            BiquadType::HighPass,
                            pj(params, "hpfFreq", 80.0),
                            pj(params, "hpfQ", 0.7),
                            0.0,
                            48000.0,
                        ),
                    });
                }
                for (prefix, default_freq) in [
                    ("lowShelf", 120.0),
                    ("band1", 500.0),
                    ("band2", 1500.0),
                    ("band3", 4000.0),
                    ("band4", 9000.0),
                    ("highShelf", 12000.0),
                ] {
                    if !pb(params, &format!("{prefix}Enable"), false) {
                        continue;
                    }
                    let ty = match ps(params, &format!("{prefix}Type"), "peaking").as_str() {
                        "lowshelf" => BiquadType::LowShelf,
                        "highshelf" => BiquadType::HighShelf,
                        "notch" => BiquadType::Notch,
                        "bandpass" => BiquadType::BandPass,
                        "lowpass" => BiquadType::LowPass,
                        _ => BiquadType::Peaking,
                    };
                    let f0 = pj(params, &format!("{prefix}Freq"), default_freq);
                    let g0 = pj(params, &format!("{prefix}Gain"), 0.0);
                    let q0 = pj(params, &format!("{prefix}Q"), 1.0);
                    bands.push(EqBand {
                        ty,
                        param_freq: format!("{prefix}Freq"),
                        param_gain: format!("{prefix}Gain"),
                        param_q: format!("{prefix}Q"),
                        default_freq: f0,
                        default_gain: g0,
                        default_q: q0,
                        gain_is_db_param: true,
                        filter: Biquad::new(ty, f0, q0, g0, 48000.0),
                    });
                }
                if bands.is_empty() {
                    // No enabled bands — the effect is a no-op; skip the stage.
                    continue;
                }
                Box::new(EqCascade { bands })
            }
            "compressor" => Box::new(Compressor::new()),
            "limiter" => Box::new(Limiter::new(pj(params, "lookaheadMs", 5.0), 48000.0)),
            "noise-gate" => Box::new(GateExpander {
                mode: GateMode::Gate,
                gain: 0.0,
                env: 0.0,
                open: false,
                hold_frames: 0,
            }),
            "expander" | "gate-expander" => {
                let mode = if effect.kind == "expander" || ps(params, "mode", "gate") == "expander"
                {
                    GateMode::Expander
                } else {
                    GateMode::Gate
                };
                Box::new(GateExpander {
                    mode,
                    gain: 1.0,
                    env: 0.0,
                    open: false,
                    hold_frames: 0,
                })
            }
            "de-esser" => Box::new(DeEsser {
                det_l: Biquad::new(
                    BiquadType::HighPass,
                    pj(params, "freqHz", 6500.0),
                    1.0,
                    0.0,
                    48000.0,
                ),
                det_r: Biquad::new(
                    BiquadType::HighPass,
                    pj(params, "freqHz", 6500.0),
                    1.0,
                    0.0,
                    48000.0,
                ),
                env: 0.0,
                gr: 1.0,
                last_freq: f64::NAN,
            }),
            "de-hum" => {
                let base = ps(params, "baseFreq", "60").parse::<f64>().unwrap_or(60.0);
                let harmonics = pj(params, "harmonics", 4.0) as usize;
                let q = pj(params, "notchQ", 18.0);
                let notches = (1..=harmonics)
                    .map(|h| base * h as f64)
                    .take_while(|f| *f <= 18000.0)
                    .map(|f| Biquad::new(BiquadType::Notch, f, q, 0.0, 48000.0))
                    .collect();
                Box::new(DeHum { notches })
            }
            "noise-reduction" => Box::new(NoiseReduction),
            "pitch-shift" => Box::new(PitchShift),
            "de-click" => Box::new(DeClick {
                max_click_ms: pj(params, "maxClickMs", 5.0),
            }),
            "delay" => Box::new(Delay {
                ping_pong: pb(params, "pingPong", false),
            }),
            // Modulation (native offline mirrors of the preview graphs).
            "chorus" => Box::new(Chorus {
                triangle: ps(params, "waveform", "sine") == "triangle",
                depth_ms: pj(params, "depthPct", 30.0) / 100.0 * 5.0,
                spread_ms: pj(params, "spreadMs", 8.0),
            }),
            "flanger" => Box::new(Flanger {
                triangle: ps(params, "waveform", "sine") == "triangle",
                phase_off: pj(params, "phaseDeg", 90.0) / 360.0,
            }),
            "phaser" => Box::new(Phaser {
                stages: ps(params, "stages", "4")
                    .parse::<usize>()
                    .unwrap_or(4)
                    .clamp(2, 8),
                center: pj(params, "centerHz", 800.0).clamp(40.0, 20000.0),
                spread_oct: pj(params, "spread", 50.0) / 50.0,
            }),
            "graphic-eq" => Box::new(GraphicEq {
                // Canonical frontend contract is 30 bands (b1..b30 +
                // masterGainDb). Legacy "bands" values (10/20) are ignored;
                // the GraphicEq stage itself clamps to 30.
                band_count: 30,
            }),
            "multitap-delay" => Box::new(MultitapDelay),
            "analog-delay" => Box::new(AnalogDelay {
                mode: match ps(params, "mode", "tape").as_str() {
                    "tape-tube" => 1,
                    "analog" => 2,
                    _ => 0,
                },
            }),
            "tube-compressor" => Box::new(TubeCompressor),
            "channel-mixer" => Box::new(ChannelMixer),
            "reverb" => Box::new(Reverb {
                room_size: ps(params, "roomSize", "room"),
            }),
            "stereo-tools" => Box::new(StereoTools),
            "speech-focus" => Box::new(SpeechFocus),
            "audio-saturation" => Box::new(Saturation),
            other => {
                // Hard fail (contract): no native implementation → no export.
                return Err(format!(
                    "audio effect '{}' has no native implementation (clip {}); \
                     export refused rather than silently dropping the effect",
                    other, clip_id
                ));
            }
        };
        stages.push((stage, auto, label));
    }

    Ok(Rack { stages })
}

#[allow(clippy::too_many_arguments)]
fn eq_band(
    ty: BiquadType,
    freq_param: &str,
    gain_param: &str,
    default_freq: f64,
    default_gain: f64,
    default_q: f64,
) -> EqBand {
    EqBand {
        ty,
        param_freq: freq_param.to_string(),
        param_gain: gain_param.to_string(),
        param_q: String::new(),
        default_freq,
        default_gain,
        default_q,
        gain_is_db_param: false,
        filter: Biquad::new(ty, default_freq, default_q, default_gain, 48000.0),
    }
}
