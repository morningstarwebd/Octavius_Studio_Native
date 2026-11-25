# Audio mailbox param classification — full enumeration (2026-11-10)

Every `(effect kind, param)` pair for every **live-eligible** (block-safe,
streaming-DSP) audio effect kind in `is_live_safe_kind`, classified against
`param_mailbox::param_capability`. Live-eligibility gates the mailbox routes:
mailbox edits land on live rack only for block-safe kinds; everything else
goes Lane B (whole-clip re-render). Whole-buffer-only kinds (noise-reduction,
de-click, pitch-shift, time-stretch) are Structural by design and excluded
from the tables except where noted.

**Classification rule (unchanged):** a param is Continuous iff it is a scalar
recomputed per 128-frame block or per sample, with persistent state living in
the stage struct, and changing it at an arbitrary block boundary cannot
corrupt topology, delay geometry, filter order, routing, or measurement
injection. Everything else is Structural.

**Notation:** pre-2026-11-10 = old table; 2026-11-10 = this change. Types:
C = Continuous (mailbox/Lane A, slewed), S = Structural (Lane B re-render).

## Table 1 — Kinds newly classified Continuous in 2026-11-10 (audit diff)

| Kind | Params → Continuous | Params → Structural | Notes |
|---|---|---|---|
| amplify-gain | `gainDb` `leftGainDb` `rightGainDb` `channelLink` | — | stateless per-block gain; unlinked L/R gains are independent scalars |
| noise-gate | `thresholdDb` `rangeDb` `attackMs` `releaseMs` `holdMs` `hysteresisDb` `ratio` | — | GateExpander envelope/hold state persists per stage; same class as compressor |
| expander | `thresholdDb` `rangeDb` `attackMs` `releaseMs` `holdMs` `hysteresisDb` `ratio` | — | GateExpander(mode=Expander) |
| gate-expander | `thresholdDb` `rangeDb` `attackMs` `releaseMs` `holdMs` `hysteresisDb` `ratio` | — | GateExpander(explicit mode) |
| de-esser | `freqHz` `thresholdDb` `reductionDb` `attackMs` `releaseMs` | `bandwidthOct` | freq re-coeffs persistent detector biquads; bandwidth change alone is swallowed by the `last_freq` guard (silent dead edit) → Structural |
| de-hum | `reductionDb` | `baseFreq` `harmonics` `notchQ` | only the blend gain is per-block; notch chain is construction-time topology |
| channel-mixer | `leftFromLeftPct` `leftFromRightPct` `rightFromLeftPct` `rightFromRightPct` `invertLeft` `invertRight` | — | per-block routing matrix, stateless |
| stereo-tools | `monoFold` `swapChannels` `invertPhaseL` `invertPhaseR` `widthPct` `pan` | — | M/S math per block, no state |
| audio-saturation | `drive` `bias` `toneHz` `mixPct` `outputGainDb` | `mode` | drive/bias are per-call scalars (`d`, `bias`); toneHz re-coeffs the persistent tone Biquad; mode rebuilds the waveshaper topology |

`normalize` stays **entirely Structural**: gains are built from
**measurement-injected** params (`__measuredPeakDb/L/R`,
`__measuredLufs` for loudness-normalize); the target params
(`targetPeakDb`, `maxBoostDb`, `maxCutDb`, `normalizeChannelsTogether`) only
take effect at plan build time and mailbox writes would be silently ignored.
`loudness-normalize`'s `targetLufs`/`truePeakCeiling` **are** Continuous
(they reach the persistent streaming limiter as live targets); its
`__measuredLufs` stays Structural.

## Table 2 — Kinds already classified (no change), for completeness

| Kind | Continuous | Structural |
|---|---|---|
| parametric-eq / bass-treble | `hpfFreq hpfQ` `lowShelf*` `highShelf*` `band1..4Freq|Gain|Q` `bassFreq bassGain trebleFreq trebleGain` | enabling bands, `hpfEnable`, topology |
| graphic-eq | `masterGainDb`, `b0..b30` | out-of-range bands, topology |
| compressor | `thresholdDb ratio attackMs releaseMs kneeDb makeupGainDb inputGainDb mix` | `linked`, sidechain routing |
| limiter | `ceilingDb thresholdDb releaseMs outputGainDb` | `lookaheadMs` (ring geometry) |
| reverb | `wetPct dryPct` | `roomSize decay damping preDelay` (IR construction) |
| delay | `timeMs feedbackPct wetPct dryPct mixPct lowCutHz highCutHz` | `pingPong` (topology) |
| chorus | `rateHz mixPct` | `depthPct spreadMs waveform` (modulation construction) |
| flanger | `rateHz depthPct mixPct feedbackPct` | `phaseDeg waveform` |
| phaser | `rateHz depthPct mixPct feedbackPct` | `stages centerHz spread` (all-pass sweep topology) |
| multiband-compressor | crossovers, per-band dyn 6×4, `mix outputGainDb` | per-band Solo/Bypass, band count |
| scientific-filter | `cutoffHz gainDb` | `family mode order rippleDb` (redesign) |
| standalone-filter | `cutoffHz q gainDb mix` | `mode slopeDb` |
| tube-compressor | `thresholdDb ratio attackMs releaseMs outputDb` | — |
| loudness-normalize | `targetLufs truePeakCeiling` | `__measuredLufs` |
| speech-focus | `amount clarity backgroundSuppression` | — |
| fft-filter | `lowGainDb midGainDb highGainDb mix` | implicit window/hop (fixed) |
| dereverb | `reductionDb rt60 mix` | — |

## Table 3 — Persistent silent-risk findings from the enumeration

These are mailbox-routing traps found during this pass (recorded so the
contract above stays honest):

1. **de-esser `bandwidthOct`** — detector biquads only re-coeff when
   `freqHz` moves (`last_freq` guard, restoration.rs:28-33). A mailbox-only
   bandwidth edit applies nothing. Classified Structural with a note at the
   implementation site. Fix (separate change): re-coeff when either moves.
2. **de-hum** — chain topology is snapshotted at construction; only the dry
   blend is live (`reductionDb`). `baseFreq`/`harmonics`/`notchQ` are
   silently inert unless a rebuild happens. Structural.
3. **normalize / loudness-normalize__measured\*** — measurement injection is
   part of plan build; mailbox writes to measured peaks are ignored.
4. **delay `timeMs`** — Continuous, but note the delay line is sized at
   construction; values outside the allocated window are clamped inside the
   DSP. Editor/UI clamps to the same range — no silent destruction, just
   note the shared window.
5. **keyframe lanes always own their parameter** — a keyframed param is
   never mailbox-applied, regardless of this table (enforced in
   `set_effect_param` via `param_is_animated`).

## 10 · 2026-11-10 second pass — slew classes (audio_session::slew_class_for)

Corrected per the five expectations (see DECISIONS.md):

- **Hz params → ln-domain 15 ms (SlewClass::Frequency)**: de-esser `freqHz`,
  saturation `toneHz`, EQ shelf/band Freq names, delay/chorus/flanger/phaser
  `*Hz`/`cutoffHz`. No Hz param routes to linear slew. **PASS** — verified all.
- **Control-side ballistics → Instant**: `attackMs` `releaseMs` `holdMs`
  `hysteresisDb` `thresholdDb` `ratio` `kneeDb` — no claim cross the signal
  path; applied whole at block edge.
- **Closed-floor gain → GainLike τ=8 ms**: gate/expander `rangeDb`. Linear
  gain ramp, not ballistics — a step here is a gain step while the gate is
  closed.
- **Signal-path scalars → GainLike τ=8 ms**: saturation `drive` `bias`
  `mixPct` `outputGainDb`; stereo-tools `widthPct` `pan`; channel-mixer
  routing matrix; amplify-gain `leftGainDb`/`rightGainDb`/`gainDb`.
- **`stereo-tools.pan` note**: pan is applied per block against the M/S
  stage — its value drives L/R gain cross-fade (linear in pan). A ±15 ms
  constant-power ramp would be the alternate approach; the chosen linear
  ramp is fine for a ±100 range gesture and matches the export math (linear
  pan coefficients) — NOT a perceptual pan law.
- **`delay.timeMs`**: Structural + named TODO — mailbox has no jump class;
  a linear slew over the delay line is a pitch shifter. The fallback-swap
  machinery is the planned carrier once a jump+crossfade class lands.
- **No-Default guard**: every Continuous entry of the whitelist maps to an
  explicit `Frequency`/`Instant`/`GainLike` class — enforced by
  `slew_classes_are_explicit_no_silent_default_regressions`
  (audio_session.rs) and `capability_table_holds` (param_mailbox.rs).
- **Mid-slew seek (verified, consistent)**: `seek_ms` → `publish_plan`
  rebuilds LocalLive from `prep` (latest delivered targets; mailbox delivery
  writes prep at apply time), never from the mid-slew interpolated rack
  state; in-flight `live.smoothers` live in the old rack and die with it.
  Re-seed of the rebuilt rack is latest-value (mailbox shadow == prep at
  delivery). Deviation ≤ τ vs the export path for the same mid-gesture
  snapshot; bit-exactness holds at rest and at slew boundaries (as the rack
  swap tests assert). Not escalated — consistent, as documented.

## Verification

`capability_table_holds` in `param_mailbox.rs` asserts every entry above at
build time; the suite runs it. No benchmarks are claimed for this change.
