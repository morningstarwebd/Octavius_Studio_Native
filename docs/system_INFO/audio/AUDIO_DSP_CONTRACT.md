# AUDIO DSP CONTRACT

**Status:** Binding. This document is the contract between the TypeScript implementation
(preview, Web Audio) and the Rust implementation (native export, `native-export-runtime/crates/audio`).
No effect may ship unless both sides implement **exactly** what is written here, and the
test vectors in §20 pass on both sides.

**Supersedes:** any contradicting statement in the Audio Engine V2 plan, including:

| # | Plan statement (superseded) | Contract statement |
|---|---|---|
| C1 | De-Hum `g = 10^(−reduction/20); y = (1−g)x + g·notched` | Corrected blend, §10.1 |
| C2 | Stereo width uses √2-normalized M/S ("power-correct") | Gain-compensated ½-variant, §12.1 |
| C3 | True peak "4× oversampling (polyphase/linear)" | Fixed BS.1770-5 Annex 2 FIR, §3.4 |
| C4 | NR latency "N−H = 768" declared from N,H alone | Derived from declared framing, §11.1, enforced by impulse test |
| C5 | De-Click "AR interpolation from surrounding 5 ms" | Fully frozen constants + procedure, §12.3 |
| C6 | Reverb "IR bytes identical ⇒ exact tail parity" | Same IR + same convolution architecture + numeric tolerance, §13.1 |
| C7 | Delay automation "pitch-bend is standard, documented" | Explicit smooth/stepped mode, §13.2 |
| C8 | Compressor linked `L=max(L_L,L_R)` (unfrozen choice) | Frozen peak-linked detector, §8.1 |
| C9 | Loudness "existing TS wasm is the reference" | Standard + external vectors are authority, §15.1 |
| C10 | `buildChain(resolvedParams)` receives lanes | `buildChain(staticParams)` = topology only; lanes are a separate RuntimeParameterStream, §4 |
| C11 | "per-block curve evaluation" (loose wording) | Four explicit accuracy modes, §2 |

**Change control:** any edit to §3, §5–§15, or §20 requires updating the fixture files
(§20.4) and re-running the parity suites on both sides in the same change.

---

## Verification addendum — 2026-11-09 (non-normative diagnostic record)

Recorded by the 2026-11-09 audio engine re-audit; the binding sections above are unchanged (change control applies). Where this document and the running code diverge:

1. **Preview authority is native, not Web Audio.** The audible preview is the `AudioSession` (`rust/engine/crates/octavius-playback/src/audio_session.rs`): render worker → 128-frame blocks → SPSC ring (default 2048 f ≈ 42.7 ms) → zero-DSP cpal callback. The §2 "Mechanism (preview)" column describes the TS parity mirror (`apps/editor-ui/src/features/editor/audio/`), which is dev/test-only.
2. **Sample rate is fixed 48 kHz natively** (`SESSION_RATE`); §1's "Preview: the live `AudioContext` rate" applies to the TS mirror only.
3. **§16 master stage steps 3–4 (QC pass; ceiling enforcement) are not implemented anywhere** — live playback applies master volume only; export sums clips and hands the mix to ffmpeg with no QC/true-peak/ceiling stage. The contract's removal of per-mix-sample soft clip (§16.1) *is* implemented (pure additive f32 sum, no soft clip).
4. **§17 track-level effects (V1: NR on a track bus) are not implemented** — all effects are per-clip; no track bus exists anywhere in the codebase.
5. **§18 "Analysis drawer: TS-only" is superseded** — the drawer taps the native session at 20 Hz (`TAP_INTERVAL_MS=50`, `audio-analysis-engine.ts`) and renders `ner_audio::analysis` results (BS.1770-4 LUFS/true-peak/LRA); the TS engines remain as fallback only.
6. The §2/§3.6 default `τ = 15 ms` is DSP-internal and unchanged; the native *mailbox* slews Continuous param deliveries at a 20 ms time constant at block boundaries (`TAU_MS = 20.0`, `audio_session.rs`) — a transport detail, not a DSP change.
7. **No performance figures in this document are measured.** The re-audit found zero benchmarked CPU costs for any effect on any hardware; `batch_2b_stage_b_streaming_benchmark` output has never been archived.

---

## 1. Global conventions

| Item | Value |
|---|---|
| Sample domain | `f32`, planar (one buffer per channel), non-interleaved |
| Block size | 128 frames (both runners; worklets receive 128-frame quantum) |
| Sample rate | Export: fixed 48 000 Hz. Preview: the live `AudioContext` rate. All time constants defined in seconds; all latencies reported in samples at the host rate |
| Internal headroom | No effect clamps output. Floating point may exceed ±1.0 inside the chain. Only the **master delivery stage** (§16) enforces a ceiling |
| dB floor | −120 dB. `ε_amp = 1e-12`, `ε_pow = 1e-30` |
| Denormals | Add `1e-20` to every recursive state update (identical trick both sides) — no platform FTZ assumptions |
| State initialization | All delay lines zero; all envelopes −120 dB; all AR coefficients zero; PRNG seeded per §13.1 |
| Clip boundaries | Input is zero outside `[trim.from, trim.to)`. Every effect resets state at clip start. `latencySamples` zeros are inserted before clip content by the host; `tailSeconds` is appended by the host |
| Channel counts | V1 = mono or stereo only. Effects declare `channelBehavior` and receive/return the declared layout |
| Default numeric tolerance | Algorithms authored once per §2 "shared" status: max-abs ≤ 1e-5. Algorithms mirrored from native Web Audio nodes: max-abs ≤ 1e-3 **or** swept-sine response within 0.25 dB (§20) |

---

## 2. Accuracy modes

Every `(effect, parameter)` pair declares exactly one mode:

| Mode | Definition | Mechanism (preview) | Mechanism (native) |
|---|---|---|---|
| `audioParam` | Value changes are scheduled on a native `AudioParam`; sample-interpolated by the audio thread | `setValueAtTime` / `linearRampToValueAtTime` / `exponentialRampToValueAtTime` at rack-build time | Per-block evaluation of the lane + the algorithm's own smoothing |
| `block` | One lane evaluation per 128-frame block; the effect smooths internally | Lane payload delivered to the worklet on build; processor interpolates with τ = 15 ms one-pole | Same: per-block lane evaluation + τ = 15 ms one-pole |
| `sample` | Parameter may vary sample-by-sample | (reserved — no V1 user) | (reserved) |
| `static` | Immutable for the lifetime of the effect instance. Topology-affecting parameters are **always** static | Initial value only | Initial value only |

**Automation interpolation domains** (applies to lane evaluation on both sides):

| Parameter domain | Interpolate in | Convert at DSP |
|---|---|---|
| dB (gain, threshold, reduction, makeup) | linear in dB | `10^(dB/20)` |
| frequency (Hz) | linear in `ln f` | `exp(·)` |
| time (attack, release, delay ms) | linear in ms | seconds |
| unitless (Q, mix %, pan, width %) | linear | as declared |

Lane keyframes use the existing keyframe-store interpolation per segment
(`linear` / `hold` / smooth as stored). `hold` = `setValueAtTime` only (preview) /
zero-order-hold per block (native).

---

## 3. Shared math (frozen)

Both sides implement these exactly; the fixture test (§20.4) asserts agreement.

### 3.1 Level

```
dbToGain(dB)    = 10^(dB/20)
gainToDb(g)     = 20·log10(max(g, 1e-6))          // used for meters only
ampToDb(x)      = 20·log10(max(|x|, ε_amp))       // floor −120 dB
```

### 3.2 Perceptual UI mappings (UI slider position x ∈ [0,1] → value)

```
logMap(x, fmin, fmax)     = fmin · (fmax/fmin)^x        // frequency, attack/release
logMapInv(f, fmin, fmax)  = ln(f/fmin) / ln(fmax/fmin)
```

### 3.3 Pan (equal-power)

```
p ∈ [−1, 1] (UI −100…100 → p/100)
θ = (p + 1) · π/4
Lgain = cos θ,  Rgain = sin θ
```
A mono input y[n] is written to both channels after these gains. At p = 0: 0.7071/0.7071.

### 3.4 True peak (single reference algorithm for meter, Peak Normalize, Limiter, master QC)

4× oversampling using the **ITU-R BS.1770-5 Annex 2 FIR**: 48 coefficients,
12 per phase. The coefficient table is **not** re-typed on either side; it lives in
`native-export-runtime/fixtures/truepeak-fir48.json` (values transcribed once from the
standard) and both TS (`audio/dsp/measure.ts`) and Rust (`dsp/measure.rs`) read it
through the generated fixture module. The FIR is applied per channel over the whole
buffer (offline) or a sliding 12-tap window per phase (streaming), then
`tp = max |y|` over all 4 phases.

Validation vector: sine at `fs/8` (6 kHz @ 48 k), phase offset `π/8`, peak amplitude 1.0
→ sample peak ≈ 0.9239, true peak ≈ 1.000 (±0.05 dB). 997 Hz −1 dBFS → TP within
0.05 dB of sample peak.

### 3.5 Windows

Hann: `w[j] = 0.5·(1 − cos(2πj/N))`, j ∈ [0, N). Used for all STFT (NR, analysis
drawer). COLA-compliant at 75 % overlap with WOLA (same window on synthesis).

### 3.6 Smoothing

```
α = exp(−blockFrames / (τ · fs))        // per block
state += (1 − α) · (target − state)
```
Default τ = 15 ms unless the effect declares otherwise. Ballistics (compressor/gate/
de-esser attack/release) use the same recurrence with the effect's own τ.

### 3.7 Mid/Side (gain-compensated width)

```
M = (L + R) / 2
S = (L − R) / 2
L' = M + w · S
R' = M − w · S            // w = widthPct / 100
```

Properties (all are test vectors): `w = 1` ⇒ exact identity for **every** input;
`w = 0` ⇒ `L' = R' = (L+R)/2`; for mono/correlated input `L = R = x`, `w = 0` ⇒ `y = x`
(**0 dB change — no +3 dB surprise**); for uncorrelated L/R, `w = 0` ⇒ −3 dB relative to
each channel (natural fold-down, documented).

The √2-orthonormal variant (`M=(L+R)/√2`) was **rejected**: it is orthonormal but
raises mono content by +3.01 dB at `w = 0`, which violates gain neutrality of the
width control in a video editor.

---

## 4. Static configuration vs runtime parameter streams

```
EffectDef.buildChain(staticParams) → AudioChainSpec + node/param handles
        │                        (topology ONLY; static-mode params live here)
AutomationResolver(clip, effect)
        ├─ static fallback value per param (from effect.params)
        └─ AutomationLane[]  per (effectId, paramKey)   [from keyframe store]
        ↓
RuntimeParameterStream  ── bound by the RUNNER ──►  preview nodes / Rust DSP
```

Rules:
1. `buildChain` **never** sees lanes and **never** branches on preview/export.
2. An effect must not require topology changes to follow automation; any parameter
   whose value changes the node graph (band type, enable, mode, pingPong, fftSize,
   lookahead, baseFreq, harmonics…) is `static`.
3. Runners bind streams: `audioParam` → AudioParam scheduling; `block` → lane
   evaluator + effect-internal smoothing; `static` → initial value.
4. When no lanes exist, the resolved stream degenerates to the static values and the
   rendered audio must be bit-identical to today's static path (regression guarantee).

---

## 5. Gain — `amplify-gain` (insert)

| Field | Contract |
|---|---|
| Input/Output domain | mono/stereo → same layout, `channelBehavior: preserve` |
| Controls | `gainDb` P −24…+24 dB step 0.1 def 0 (`audioParam`, dB-domain lanes); `channelLink` P toggle def on (static); `leftGainDb`/`rightGainDb` A −24…+24 def 0 (`audioParam`, requires channelLink=false); `invertL`/`invertR` A toggle def off (static) |
| Equations | linked: `y = dbToGain(gainDb(t)) · x`. unlinked: `yL = dbToGain(leftGainDb(t))·xL`, `yR = dbToGain(rightGainDb(t))·xR`. invert adds a −1 stage per channel |
| Smoothing | none needed (audioParam interpolation or per-block dB-linear lanes) |
| State | none |
| Latency / tail | 0 / 0 |
| Boundary | multiply applied uniformly inside the trim window |
| Preview algorithm | `GainNode` (linked); `ChannelSplitter → 2×Gain → ChannelMerger` (unlinked), existing topology |
| Native algorithm | per-sample multiply; per-block lane eval in dB |
| Visualization | `type: "meter"`, dataSource `input|output` + 1:1 transfer mini-graph (slope = gain) |
| Keyframes | gainDb, leftGainDb, rightGainDb — interpolate in dB |
| Export behavior | identical equations, 48 k |
| Test vectors | (V1) −12 dBFS sine + 6 dB → −6.02 ±0.05 dB. (V2) lane 0→+6 dB over 1 s: value at t=0.5 s = +3.0 dB (±0.1). (V3) unlinked L/R independence |
| Tolerance | shared ≤ 1e-5 |

## 6. Peak Normalize — `normalize` (utility, Delivery)

| Field | Contract |
|---|---|
| Domain | mono/stereo → same, `channelBehavior: linked|independent` |
| Controls | `targetPeakDb` P −24…0 def −1; `mode` A peak\|truePeak def peak; `maxBoostDb` A 0…+24 def 24; `maxCutDb` A 0…−24 def −24 (magnitude 24); `channelsTogether` A def on. **All static — not keyframeable** (analysis/correction op; level-over-time belongs to Gain) |
| Equations | peak mode: `Pdb = 20·log10(max|x[n]|)` over the clip buffer (both channels pooled when linked, per-channel when independent). truePeak: same with the §3.4 oversampled max. `Gdb = clamp(targetPeakDb − Pdb, −maxCut, +maxBoost)`; `y = dbToGain(Gdb)·x` |
| Measurement timing | Recomputed from the actual rendered source buffer at render time (preview: host injects `__measuredPeakDb`/`__measuredPeakL/R`; native: measures the decoded buffer). Never cached across source edits |
| Latency / tail | 0 / 0 |
| Preview algorithm | static `GainNode` after measurement |
| Native algorithm | buffer scan + multiply |
| Visualization | before/target/after peak bars + "Applied gain" readout |
| Export behavior | identical |
| Test vectors | −6.02 dBFS sine → target −1 ⇒ G = +5.02, out peak −1.00 ±0.02; boost/cut clamps; truePeak catches fs/8 inter-sample overshoot (§3.4 vector through the effect) |
| Tolerance | shared ≤ 1e-5 |

## 7. Parametric EQ — `parametric-eq` (insert; Bass & Treble = Simple mode alias)

| Field | Contract |
|---|---|
| Domain | mono/stereo → same, `channelBehavior: independent` (per-channel filter state) |
| Controls | HPF: `hpfEnable` P def on (static), `hpfFreq` P 20…2k def 80 (`audioParam`), `hpfQ` A 0.1…12 def 0.7 (`audioParam`). Bands 1–4: `bNEnable` (static), `bNType` peaking\|notch\|bandpass (static), `bNFreq` 20…20k (`audioParam`), `bNGain` ±18 dB (`audioParam`), `bNQ` 0.1…20 (`audioParam`). Shelves: `lowShelf*`/`highShelf*` as bands (gain/freq `audioParam`), highShelf type may be lowpass (static). LPF: `lpfEnable` (static), `lpfFreq` 2k…20k (`audioParam`). Simple mode (UI only): Bass/Treble/Presence map onto lowShelf.gain / highShelf.gain / band1(freq 3k).gain |
| Equations | RBJ cookbook biquads per band; recurrence `y[n] = (b0·x[n] + b1·x[n−1] + b2·x[n−2] − a1·y[n−1] − a2·y[n−2]) / a0`; peaking gain uses `A = 10^(gainDb/40)`; per-channel state; disabled bands drop from topology |
| Automation → coefficients | Params are `audioParam` (preview ramps; `hpfFreq`/`lpfFreq`/band freq exponential ramps). Native: per-block lane eval + §3.6 smoothing (τ 15 ms) → **coefficients recomputed per 128-frame block from smoothed params**. Never replace coefficients sample-to-sample |
| Latency / tail | 0 / 0 |
| Preview algorithm | `BiquadFilterNode` cascade (existing) |
| Native algorithm | `dsp/biquad.rs` cascade, RBJ coefficients |
| Visualization | `type: "eq"`, dataSource `filterResponse` — composite response = Σ band dB on log grid 24 pts/oct 20 Hz–20 kHz via `getFrequencyResponse` (deterministic from params) + live FFT overlay (dataSource `input|output`, Pre/Post toggle). **Response and spectrum are separate data, never merged** |
| Keyframes | freq/gain/Q of every band + HPF/LPF freq & Q. Type/Enable never |
| Export behavior | identical coefficients at 48 k |
| Test vectors | all bands off ⇒ 0 dB @1 kHz; peaking +6 @1k Q1 ⇒ +6 ±0.1 @1k; notch 50 Hz Q18 ⇒ ≥30 dB atten; swept-sine response parity TS↔Rust ≤0.25 dB; lane f: 100→1k over 1 s: value at 0.5 s = 316.2 Hz ±1 %; no click at lane boundaries (block-coefficient delta check) |
| Tolerance | response-domain (§20.2) |

## 8. Compressor — `compressor` (insert; **worklet-authored, replaces DynamicsCompressorNode**)

| Field | Contract |
|---|---|
| Domain | stereo (mono treated as L only), `channelBehavior: linked|independent` |
| Controls | `thresholdDb` P −60…0 def −18 (`block`); `ratio` P 1…20 def 3 (`block`); `attackMs` P 0.1…200 logMap def 10 (`block`); `releaseMs` P 10…1000 logMap def 100 (`block`); `makeupGainDb` P −12…+24 def 0 (`block`); `kneeDb` A 0…40 def 6 (`block`); `inputGainDb` A −24…+24 def 0 (`block`); `mix` A 0…100 def 100 (`block`); `link` A linked\|independent def linked (static) |
| **Detector (frozen)** | Peak-linked: per channel `Lch = ampToDb(env_ch)`, env = one-pole rectified with attack/release ballistics (§3.6, τ = attackMs/releaseMs, direction-dependent α). **Linked mode: `L = max(L_L, L_R)`; one detector → one gain, applied identically to both channels.** Independent: separate detector+gain per channel. Energy-linked was considered and rejected (image-center bias on asymmetric material) — recorded here as the frozen decision |
| Gain computation | hard knee: `GR = (1 − 1/R)·(L − T)` for `L > T`, else 0. Soft knee `W > 0`, `|L−T| ≤ W/2`: `GR = (1 − 1/R)·(L − T + W/2)² / (2W)`; continuous at `T ± W/2`. Gain applied: `g = dbToGain(GR + makeupGainDb)` |
| Output | `y = mix/100 · g·x' + (1 − mix/100)·x'` where `x' = dbToGain(inputGainDb)·x` |
| Latency / tail | 0 / 0 |
| Preview algorithm | `compressor-processor` AudioWorklet (new) implementing exactly this recurrence; GR posted to meter tap |
| Native algorithm | `dsp/dynamics.rs` — identical recurrence, per-block param eval |
| Visualization | `type: "transfer"` from `getTransferCurve(params)` (deterministic) + `type: "meter"` GR + in/out peaks |
| Keyframes | all numeric params; interpolate in dB for dB params, linear for ratio/mix, ms-linear for attack/release |
| Export behavior | identical; GR stats written to export diag |
| Test vectors | −10 dB sine steady state, T −18 R 3 ⇒ out ≈ −15.33 ±0.3 dB; knee continuity (GR difference < 0.1 dB across T±W/2 boundary); linked ⇒ identical gain both channels even with L-only tone; lane on threshold t=0/.5/1 honored both sides |
| Tolerance | shared ≤ 1e-5 |

## 9. Gate / Expander — `gate-expander` (insert; merges `noise-gate` + `expander`)

| Field | Contract |
|---|---|
| Domain | mono/stereo, `channelBehavior: linked|independent` (same detector law as §8, frozen peak-linked max) |
| Controls | `mode` P gate\|expander def gate (static); `thresholdDb` P −80…0 def −45 (`block`); `rangeDb` P 0…−80 def −60 (`block`); `attackMs` P 0.1…200 def 5 (`block`); `releaseMs` P 5…2000 def 150 (`block`); `holdMs` A 0…1000 def 50 (static); `hysteresisDb` A 0…12 def 3 (static); `ratio` A 1…20 def 2 (`block`, requires mode=expander); `kneeDb` A 0…24 def 6 (static) |
| Equations | detector as §8. Gate: target gain `rangeDb` when `L < T − hysteresis`, `0` when `L > T`; between: hold last zone. Expander: `GR = (R−1)·(T − L)` for `L < T`, floored at `rangeDb`. Gain envelope: attack when opening, hold timer, release when closing; never opens past 0 dB |
| Latency / tail | 0 / 0 |
| Preview / native | worklet `gate-processor` (extended) / `dsp/dynamics.rs` |
| Visualization | `type: "transfer"` (lower branch) + GR history meter |
| Keyframes | thresholdDb, rangeDb, ratio, attack, release |
| Migration | reducer maps legacy `noise-gate`/`expander` instances → `gate-expander` (params preserved); legacy kinds remain loadable aliases |
| Test vectors | closes to range within release+5 ms; hysteresis kills chatter for signal oscillating ±1 dB around T; expander 10 dB below T @ R=2 ⇒ −20 dB out; linked image test |
| Tolerance | shared ≤ 1e-5 |

## 10. De-Hum — `de-hum` (insert)

| Field | Contract |
|---|---|
| Domain | mono/stereo, `channelBehavior: preserve` (same filter state per channel) |
| Controls | `baseFreq` P 50\|60 (static); `harmonics` P 1…8 def 4 (static); `reductionDb` P 0…24 def 12 (`block`); `sharpnessQ` A 1…30 def 18 (static); `listenRemoved` A toggle (preview-only monitoring tap, static) |
| **Equations (corrected)** | notches: RBJ notch biquads at `k·f0`, `k = 1…harmonics`, skip `f ≥ 18 kHz`. Hum estimate: `h = x − notched` (notched = notchChain(x)). Blend factor: **`r = 1 − 10^(−reductionDb/20)`**. Output: **`y = (1 − r)·x + r·notched`**, equivalently `y = x − r·h`. Sanity: reduction 0 dB ⇒ r = 0 ⇒ y = x (bit-identical bypass); reduction 12 dB ⇒ r ≈ 0.749; reduction 24 dB ⇒ r ≈ 0.937 ⇒ hum residual ≈ −24 dB. (This supersedes the plan's inverted `g = 10^(−reduction/20)` form, which applied the full notch at 0 dB — C1) |
| Latency / tail | 0 / 0 |
| Preview algorithm | declared graph: `x → notchChain → (−1 gain) → sumA`; `x → gainA(1−r)`; `x → gainB(r) → sumB`… concretely: `out = x·(1−r) + notched·r` as an explicit 3-edge graph (dry gain, wet gain, sum) — no implicit taps |
| Native algorithm | same topology inline, per-block `r(t)` |
| Visualization | `type: "spectrum"` + notch markers at k·f0 |
| Keyframes | reductionDb only |
| Test vectors | 60 Hz + harmonics tone, reduction 12 ⇒ ≥ 18 dB attenuation at f0 (notch depth × blend); reduction 0 ⇒ bit-identical bypass; 1 kHz ripple ≤ 0.5 dB; harmonics capped below Nyquist |
| Tolerance | shared ≤ 1e-5 |

## 11. Noise Reduction — `noise-reduction` (insert; track-mode capable, §17)

| Field | Contract |
|---|---|
| Domain | mono/stereo (channels processed independently, shared profile) |
| Controls | **Learn Noise Profile** P button → writes `noiseProfile` (float[64], log-spaced band magnitudes) into effect params (**data, not a control; never automatable**); `reductionDb` P 0…24 def 6 (`block`); `sensitivity` P 0…100 def 50 (`block`); `freqSmoothing` A 0…100 def 30 (`block`); `temporalSmoothing` A 0…100 def 40 (`block`); `gainFloorDb` A −36…0 def −18 (static); `fftSize` A 512\|1024 def 1024 (static) |
| **STFT architecture (declared — latency derives from this)** | Framing: **end-aligned**; frame k spans input `[kH − N + 1 … kH]`, `N = fftSize`, `H = N/4` (75 % overlap). Analysis window = Hann (§3.5); synthesis = WOLA with the same window (COLA-compliant at 75 %). Streaming: after frame k is synthesized, output is complete through sample `kH − (N − H)`; a delay line of `N − H` samples aligns output to input time. **Derived latency: `latencySamples = N − H` (768 @ 1024, 384 @ 512)** — not asserted from N and H alone but enforced by the impulse-alignment vector below (C4) |
| Equations | profile `N(k)` from `noiseProfile` bands (linear-interpolated to bins). Per frame: `|X(k)|` → temporal EMA (α from temporalSmoothing) → mask `G(k) = max(10^(gainFloor/20), 1 − α_s·N(k)/(|X|+ε))`, `α_s = 1 + sensitivity/100·3` (over-subtraction) → 3-bin frequency smoothing → `Y = G·X` → IFFT + WOLA |
| Latency / tail | `N − H` (declared; host pre-roll compensates) / 0 |
| Preview algorithm | `spectral-nr-processor` worklet (extended: profile message, mask recurrence as written) |
| Native algorithm | `dsp/nr.rs` — identical framing, windows, mask recurrence; real-FFT (rfft) with identical scaling convention (§20.4) |
| Visualization | `type: "spectrogram"` + noise-profile overlay + reduction mask (opacity treatment, not competing lines) |
| Keyframes | reductionDb, sensitivity (optionally smoothing params). Never the profile |
| Track mode | §17 |
| Test vectors | impulse at input sample 0 ⇒ peak at output sample exactly `N−H` (±0 samples) on both sides; white noise + 1 kHz tone, learn on noise-only, reduce 12 dB ⇒ tone change ≤ 1 dB, residual noise ≥ 10 dB down; same profile + input ⇒ TS/Rust outputs ≤ 1e-5 |
| Tolerance | shared ≤ 1e-5 |

## 12. De-Click — `de-click` (insert; **new**)

| Field | Contract |
|---|---|
| Domain | mono/stereo, per-channel independent detection/repair |
| Controls | `sensitivity` P 0…100 def 50 (static); `maxClickMs` A 0.1…50 def 5 (static); `strength` P 0…100 def 100 (`block`); `detectionBand` A full\|low\|mid def full (static); `listenDetected` A toggle (preview-only, static). **No keyframes** — detector op (strength may be block-driven for fade-in of repair) |
| **Frozen constants & procedure (C5)** | 1) Predictor: order-2 AR; coefficients = ridge-regularized least squares (λ = 1e-6·trace/2) over the **previous 960 samples** (20 ms @48k), recomputed every 128-frame block. 2) Error `e[n] = x[n] − a1·x[n−1] − a2·x[n−2]`. 3) Local error energy over 240 samples (5 ms), hop 240. 4) Baseline = median of the last 20 local energies (100 ms span), `+ ε_pow`. 5) Threshold: fire when `ρ = E_local/(baseline) > T(s)`, `T(s) = 10^(4 − 0.03·s)` (s=0 → 10⁴, s=50 → ≈316, s=100 → 10). 6) Region: starts at first firing sample; extends forward while ρ > T; hard cap `maxClickSamples`; then padded ±24 samples (0.5 ms). Regions longer than the cap are left untouched and logged. 7) Repair: left AR fit on 240 samples before region start, right AR fit on 240 samples after region end; repair[i] = `wl·leftExtrap[i] + wr·rightExtrap[i]`, `wl = cos²(π·i/(2L))`, `wr = 1 − wl` (raised-cosine crossfade). 8) Blend: `y = x + (strength/100)·(repair − x)`. 9) Boundaries: region touching clip start/end uses one-sided extrapolation only; if either 240-sample fit window is unavailable, region untouched |
| Latency / tail | `latencySamples = ceil(maxClickMs·fs/1000) + 264` (region + pad + right-fit lookahead; host pre-roll compensates) / 0 |
| Preview / native | `declick-processor` worklet / `dsp/declick.rs` — both authored from this exact procedure; **detection decisions (integers) must match exactly** |
| Visualization | `type: "waveform"` with detected-click markers (clickable, audition original/repair) |
| Test vectors | 3 ms bursts × N on a sine ⇒ detected count == N on both sides; repaired SNR ≥ +15 dB vs unrepaired; clean speech false-positive rate ≤ threshold; identical marker positions TS/Rust |
| Tolerance | shared ≤ 1e-5; detection decisions exact |

## 13. Delay / Echo — `delay` (insert)

| Field | Contract |
|---|---|
| Domain | stereo, `channelBehavior: preserve` |
| Controls | `timeMs` P 10…2000 def 250 (`audioParam`); `feedbackPct` P 0…95 def 35 (`audioParam`); `wetPct` P 0…100 def 20 (`audioParam`); `dryPct` P 0…100 def 100 (`audioParam`); `pingPong` A toggle def off (static); `lowCutHz` A 20…2000 def 200 (`audioParam`); `highCutHz` A 1k…16k def 8000 (`audioParam`); **`timeMode` A `smooth`\|`stepped` def `smooth` (static)** |
| **Automation semantics (C7)** | `smooth`: delay time follows the lane per block with a **fractional-sample read pointer** (linear interpolation between the two nearest taps) ⇒ continuous time-varying delay ⇒ **Doppler/pitch modulation is the intended, documented behavior** (UI note under the control). `stepped`: delay time jumps at keyframe times (click artifacts possible; documented). Feedback safety: `g = feedbackPct/100 ≤ 0.95`, enforced by paramRules regardless of stored value |
| Equations | per channel: `y[n] = dry·x[n] + wet·d[n]`, `d[n] = loCut(hiCut(x[n − D(t)])) + g·d[n − D(t)]` — filters inside the loop (biquads, §7 coefficients); ping-pong: R-line feedback crosses into L line and vice versa via channel-indexed hops (existing declared topology) |
| Latency / tail | 0 / `tailSeconds` from the −60 dB iteration formula `min(8, D·ln(0.001)/ln(g))`, 4 s cap (kept from current def) |
| Preview / native | native `DelayNode` graph (existing) / `dsp/delay.rs` ring buffer with the identical fractional-pointer math |
| Visualization | `type: "delay"` echo-tap envelope (amplitude gᵏ at k·D) |
| Keyframes | timeMs, feedbackPct, wet, dry, cuts |
| Test vectors | impulse ⇒ echoes at k·D with gᵏ amplitude ±0.1 dB; smooth time lane 250→500 ms over 1 s on a sine ⇒ continuous pitch glide, no discontinuities > 1e-3; stepped mode ⇒ value jumps only at keyframe times |
| Tolerance | shared ≤ 1e-5 (Rust vs spec); preview vs spec response-domain |

## 14. Reverb — `reverb` (insert)

| Field | Contract |
|---|---|
| Domain | stereo, `channelBehavior: preserve` |
| Controls | `roomSize` P select 6 presets def room (static); `decaySec` P 0.1…8 def 1.8 (`audioParam`); `preDelayMs` P 0…200 def 20 (`audioParam`); `wetPct` P 0…100 def 25 (`audioParam`); `damping` A 0…100 def 40 (`block`); `dryPct` A 0…100 def 100 (`audioParam`) |
| **IR + convolution parity (C6)** | IR is generated by a seeded PRNG; the generator (room length per preset, exponential envelope `e^(−t/τ)`, `τ = decaySec/6.908` (−60 dB ≡ ×0.001), damping as a per-noise-sample one-pole lowpass `α_d = damping/100`) is authored **once as a spec** and implemented identically in TS and Rust. Fixture test: generated IR `f32` bytes **must** be identical (this is achievable — it is pure generation, no FFT). Convolution is **not** claimed byte-exact: both sides use uniform **partitioned frequency-domain convolution, partition = 1024 samples, real-FFT with the shared scaling convention (§20.4), complex multiply, IFFT, overlap-add accumulated in f64**, then cast to f32. Output tolerance: max-abs ≤ 1e-4, RMS ≤ 1e-5. (Supersedes "IR bytes identical ⇒ exact tail parity") |
| Topology | input → preDelay (DelayNode / ring buffer) → convolver → wet gain; input → dry gain; both → sum (explicit dry branch, existing) |
| Latency / tail | 0 / `preDelayMs/1000 + decaySec` (kept) |
| Keyframes | decaySec, preDelayMs, wet, dry, damping. Never roomSize |
| Test vectors | IR energy −60 dB at decaySec ±2 %; wet-only impulse ⇒ exponential tail matching τ; TS/Rust rendered tails ≤ 1e-4; wet/dry lane automation honored |
| Tolerance | ≤ 1e-4 max-abs, ≤ 1e-5 RMS |

## 15. Loudness Normalize — `loudness-normalize` (utility, Delivery)

| Field | Contract |
|---|---|
| Domain | stereo (mono → replicated to L/R for measurement, per BS.1770 channel weights) |
| Controls | `targetLufs` P −36…−8 def −14 with **presets** Social −14 / Podcast −16 / Broadcast −23 / Custom (target always displayed; no universal standard hard-coded); `truePeakCeilingDb` P −9…0 def −1; `twoPass` on (implicit). **Not keyframeable** — delivery specification |
| **Authority (C9)** | The standard (ITU-R BS.1770-5) + external validated reference vectors are the source of truth. The existing TS wasm implementation is a **compatibility reference only**. K-weighting stage coefficients are transcribed from the standard into `fixtures/kweight-coeffs.json` shared by both sides |
| Measurement | K-weighting (2-stage IIR per the standard) → mean square → 400 ms blocks, 100 ms hop (75 % overlap), channel weight G = 1.0 (L/R) → absolute gate −70 LUFS → relative gate = (energy-weighted mean above abs gate) − 10 LU → integrated `L = −0.691 + 10·log10(Σ G·z / N_blocks)` over blocks above relative gate |
| Gain application | `Gdb = clamp(target − integrated, limits from truePeak iteration)`, up to 3 iterations; safety limiter (§3.4-based ceiling) engages ⇒ final LUFS may land short — reported, not hidden |
| LRA (for the analysis drawer) | EBU Tech 3342: short-term loudness (3 s window, 100 ms hop is permitted; frozen: **1 s hop**), absolute gate −70 LUFS, relative gate = gated-block-mean − 20 LU, LRA = P95 − P10 with linear interpolation between order statistics (frozen in code + fixture) |
| Latency / tail | 0 / 0.15 (kept) |
| Preview / native | TS wasm measurement / `dsp/loudness.rs` (same coefficients, same block machinery) |
| Test vectors | locked from external reference suite in P5; provisional: stereo 997 Hz sine −20 dBFS/ch ⇒ integrated ≈ −20.1 LUFS, tolerance ±0.5 LU until the external vector pins it; silence ⇒ gated out (−Inf reported as no-data); interrupted-program gating; LRA synthetic two-level distribution ⇒ known P10/P95 spread ±0.5 LU |
| Tolerance | ±0.1 LU vs TS wasm on identical input; ±0.5 LU vs external reference until locked |

---

## 16. Master stage (both runners)

1. Sum all clip outputs (pure `f32` addition — the Rust `soft_clip` per-mix-sample
   behavior is **removed**; headroom model, C-conventions §1).
2. Append tail padding = max `tailSeconds` across clips (host-level, existing rule).
3. QC pass (non-destructive): integrated LUFS (§15 machinery), true peak (§3.4),
   sample peak, **overload count** (samples with |y| > 1.0 before ceiling).
4. Ceiling enforcement only here: if `tp > ceiling` (project delivery ceiling,
   default −1 dBTP), apply the limiter gain law (§8-style, lookahead 5 ms) and report.
5. Overloads/QC numbers are written to the export diagnostics and surfaced in the UI
   as **"Overload detected"** — never silently clamped.

## 17. Track-level effects (V1: Noise Reduction only)

- Model: `track.effects: AppliedEffect[]` (V1 cardinality 0…1, NR only).
- Preview: one worklet instance per track bus in `preview-mixer` (after clip racks,
  before master), continuous stream, one profile, `block`-mode params.
- Native: per-clip racks render into track buses → track NR runs on the bus buffer →
  sum. One profile, never per-clip re-derivation.
- The track bus is the reserved hook for future ducking; no ducking in V1.

## 18. Analysis drawer (never chained)

Waveform (per-pixel min/max), spectrum (Hann FFT, log-frequency axis), spectrogram
(STFT), peak/true-peak (§3.4), LUFS M/S/I + LRA (§15), correlation
`Σl·r/√(Σl²·Σr²)` over 300 ms, vectorscope (45°-rotated Lissajous). TS-only; the
`loudness-meter` / `spectrum-analyzer` effect kinds stop being add-able and their
panels move here. Native export runs the §16 QC only.

## 19. UI contract (unchanged from approved plan)

Card shell (header/bypass/reset/A/B → one visualization → ≤5 primary controls →
`Advanced ▾` → stopwatches only where `animatable && mode ≠ static`), categories
Repair / Tone & Dynamics / Spatial / Delivery / Analysis, hide-list (Chorus, Flanger,
Phaser, Saturation, Pitch Shift, Speech Focus behind "Show all effects"), audio kinds
apply to audio clips only (APPLY_EFFECT reducer guard), presets are parameter sets
only, "Dialogue Cleanup" rack preset = NR → De-Hum → De-Click → EQ → De-Esser →
Compressor → Limiter. Recommended order is a hint; user order is never silently
reordered.

## 20. Tests, parity, fixtures

**20.1 Per-effect vectors** — §5–§15 lists; implemented in
`video-editor/tests/audio-effect-vectors.test.ts` (TS) and
`native-export-runtime/crates/audio/tests/vectors.rs` (Rust), generated from the same
constants.

**20.2 Parity tolerances**

| Algorithm class | Rule |
|---|---|
| Shared-authored (compressor, gate/expander, limiter, NR, de-esser, de-click, de-hum blend, delay, loudness, true-peak FIR, math §3) | max-abs ≤ 1e-5; integer decisions (detection, gating) exact |
| Mirrored native nodes (Gain, EQ biquads, Stereo pan/matrix) | max-abs ≤ 1e-3 **or** swept-sine response ≤ 0.25 dB (phase not compared) |
| Reverb | ≤ 1e-4 max-abs, ≤ 1e-5 RMS (§14) |

**20.3 Keyframe vectors** — for every `audioParam`/`block` param: lanes at t=0 and
t=1 s; assert value at t = 0, 0.5, 1 s on **both** preview (scheduled/evaluated) and
native export (rendered audio measured via test tones), separately.

**20.4 Fixtures (single source of numeric truth; CI test asserts TS↔Rust sync)**
`native-export-runtime/fixtures/`:
- `audio-effect-defs.json` — kinds, params, ranges, automation modes, static flags (generated by `video-editor/scripts/export-audio-defs.ts`).
- `truepeak-fir48.json` — BS.1770-5 Annex 2 coefficients (§3.4).
- `kweight-coeffs.json` — BS.1770-5 K-weighting stage coefficients (§15).
- `convolution-scaling.json` — rfft convention + normalization factor shared by §14.
- `lra-constants.json` — Tech 3342 gates/percentile definition (§15).

**20.5 Regression guarantee** — with zero keyframes and default params, every effect's
rendered output must remain within the §20.2 tolerance of the current implementation,
except where this contract explicitly changes behavior (De-Hum depth semantics,
NR latency alignment, master soft-clip removal); those list the behavioral delta
in their sections and ship with before/after vectors.
