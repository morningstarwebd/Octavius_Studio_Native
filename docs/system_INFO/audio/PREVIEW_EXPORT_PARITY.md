> **Verification — 2026-11-09 (audio engine re-audit).** The latency and error-bound figures in this ledger (ReverbLive 1024 f ≈ 21.3 ms wet-branch lag; Limiter streaming 240 f @ 5 ms/48 kHz, derived via `ceil`; EQ seek residue ≈ 7.3e-5; `SEEK_PREROLL_MAX_FRAMES = 96,000`; block parity 26/26) were re-checked against the current source and are accurate as written. All numbers in this document are **correctness bounds, not performance timings**: no CPU-time, dropout, or buffer-underrun measurements exist for any of these paths on any recorded hardware, and the underrun counter (`StreamStats.underruns`) has never been archived.

# Preview vs Export — Audio Parity Ledger (Batch 2B Stage E)

This document records exactly where the live preview path and the offline
export mix can differ, why, and what measurable criteria are used in place of
bare sample-equality. It is the authoritative reference for interpreting
`batch 7` and the rack parity harnesses.

## 1. The two backends (intentional split)

| Path | Entry point | Convolution backend | Limiter | Timebase |
|---|---|---|---|---|
| Export | `Rack::process` (origin = 0) | `Reverb` (whole-buffer uniform partitioned overlap-save, full-signal knowledge) | whole-buffer `ext` (self-compensating direct path) | whole clip at once |
| Preview live | `Rack::process_block` (running origin) | `ReverbLive` (streaming uniform partitioned overlap-save, causal) | streaming backlog (true lookahead latency, 240 f @ 5 ms/48 kHz) | 128-frame blocks |

Both paths build from the **same** `ner_audio` crate, the same stage code,
the same automation collector (`EffectAutomation::collect`), the same
keyframe tracks, and the same bypass rules. The difference is *scheduling*,
not algorithm design — with the exceptions enumerated in §3.

## 2. Processors NOT on the live path (identical DSP, sample-exact)

`is_live_safe_kind` (builder.rs) excludes `noise-reduction`, `de-click`,
`pitch-shift` (and any unrecognized kind — hard error). Preview renders
those clips through the **whole-clip fallback**, which is the same
whole-buffer code as export. Preview and export are sample-exact for
chains containing only these processors.

## 3. Processors whose backends differ (all intentional)

### 3.1 Reverb — the only sample-wise divergence in migrated chains
Export convolves with the deterministic unnormalized noise IR from sample
0 (full-signal knowledge; wet audible from frame 0). The live streaming
`ReverbLive` is causal: it emits wet zeros for the first 1024 frames (one
partition fill) and its wet branch inherently trails the dry branch by one
partition (1024 frames ≈ 21.3 ms @ 48 kHz).

**The 1,024-frame wet partition latency is a first-class latency fact, not a
parity exemption.** It is accounted identically everywhere the engine
reasons about time:

* `ReverbLive::latency_samples()` reports 1024 (`LatencyKind::Algorithmic`).
* Wet/dry alignment is exact by construction: the dry branch is transparent,
  so `compensation_latency_samples()` stays 0 and ALC adds **no** shift —
  the dry path stays sample-aligned with unprocessed clips, and only the
  wet tail trails (as any real-time convolver must).
* Structural replacement and rack adoption treat the convolver like any
  persistent processor (no special-case timing; swap crossfade applies to
  the summed wet+dry output).
* Seek reconstruction prerolls the full IR length from the dry source
  (bit-exact for linear convolution, capped at `SEEK_PREROLL_MAX_FRAMES`
  = 96,000; reverb tails longer than 2 s are approximate).
* The live wet chain trails the export's acausal wet by exactly one
  partition plus the partition-fill ramp; both sides preserve duration and
  channel layout; synchronization of the **direct** path is unaffected.

* **Why intentional:** a real-time convolver cannot emit wet before its
  first partition completes. Keeping the exporter byte-for-byte stable
  (contract §14, frozen IR + xorshift) is a hard requirement; the
  live backend exists only because Stage B needed a persistent,
  block-safe reverb.
* **Measurable criterion:** live preview is *deterministic* — two fresh
  live sessions render bit-identically (asserted in
  `deterministic_batch_7_preview_and_export_acceptance`). The first
  1024 frames must be finite and bounded; after the partition-fill window
  the chains differ materially only through wet position/amplitude, so
  sample-wise equality is **not required and cannot be required** for
  reverb chains. All other chain stages (§2/§4) are bit-exact across the
  same boundary in the parity harness.
* **Non-reverb chains in batch 7** carry verify-tolerance 1e-4 historically;
  the re-specified test now asserts determinism + rails instead (see §5).

### 3.2 Whole-buffer vs streaming Limiter
* **Algorithm:** identical per-frame math, identical envelope order.
* **Latency derivation (not hardcoded):** `ceil(lookahead_ms / 1000 × sr)`
  evaluated per call from the actual sample rate — e.g. 240 f @ 48 kHz,
  5 ms; 221 f @ 44.1 kHz (ceil(220.5)). Any rate and any lookahead are
  honored exactly; the 240 figure is only the 48 kHz/5 ms instance.
* **Difference:** whole-buffer self-compensates (direct path unshifted;
  reported 240 f but compensation 0 via the `ext[lat..]` zero-tail trick —
  export audible timing byte-identical to pre-Stage-E); streaming emits
  through a constant-length backlog (true lookahead; reported and
  compensated identically, ALC shifts 240 f).
* **Measurable criterion:** `rack_block_parity_test` asserts **bit-exact**
  whole-buffer vs 128-block streaming equivalence at aligned grids;
  `rack_latency_test` asserts the two compensation semantics explicitly.
  The 44.1 kHz/48 kHz rate-derivation is additionally asserted in the
  Stage E acceptance tests.

### 3.3 Tube compressor & loudness-normalize (Stage D migrations)
* **Difference:** internal state machine changed from per-call fresh state
  to persistent streaming state so both backends run the same code
  structurally; loudness-normalize reports its internal 2.5 ms streaming
  brickwall (120 frames) on **both** backends (Stage D, documented).
* **Measurable criterion:** block parity 26/26 (bit-exact, migrated
  persistent-state stages at aligned grids); latency suite asserts the
  shared 120-frame report.

### 3.4 IIR cascades across a seek (not a preview/export divergence, but an
accuracy bound)
Seeking reconstructs IIR filter state from a bounded 0.5 s preroll; the
residue is measured, not assumed:
parametric-eq ≈ 7.3e-5 max abs error vs continuous playback (see
`stage_e_seek_to_destination_matches_continuous_playback_across_chains`).

## 4. What is guaranteed identical across preview and export

* Duration, channel count, clip placement on the timeline, fades, volume,
  automation evaluation times (128-frame quantization in both), bypass
  rules, measured-value injection (`__measuredLufs` etc.).
* All migrated chain DSP math (compressor ballistics, EQ biquad
  coefficients, graphic EQ banks, delay/chorus/flanger/phaser feedback
  loops, multiband crossovers + envelopes, scientific/standalone filter
  sections, FFT STFT windows) — bit-exact whole-buffer vs 128-frame-block
  at aligned grids (`rack_block_parity_test`, 26 cases, debug and release).
* Whole-buffer-only processors (§2) — the *same* code path, bit-exact.

## 5. Acceptance criteria that replace bare sample-equality

| Test | Criterion |
|---|---|
| `deterministic_batch_7_preview_and_export_acceptance` | two fresh live sessions **bit-identical**; offline mix finite + audible + covers the clip; (reverb causes the live/offline sample divergence by §3.1) |
| `live_param_change_matches_a_fresh_session_and_export_render` | post-swap audio **bit-exact** vs a from-scratch reference session after adoption + crossfade; stale residue bounded by producer backlog + 1 quantum; swap adoption counted |
| `rack_block_parity_test` | 26/26 **bit-exact** (whole vs 128-block, aligned grids), debug and release |
| `stage_e_seek_to_destination_matches_continuous_playback_across_chains` | seek window ≡ continuous playback, **per-chain gate** (not a universal max). Measured max abs error at 48 kHz, 100 ms tail: gain 0.000e0 · limiter 0.000e0 · compressor 0.000e0 · parametric-eq 7.278e-5 · delay 1.286e-3 · chorus 0.000e0 · reverb 9.835e-6 · multiband-compressor 1.432e-5 · loudness-normalize 0.000e0 · fft-filter 3.805e-5 · stereo-tools 0.000e0 |
| ALC / structural-swap tests | impulse realignment to the slowest chain; playhead unchanged; live mode preserved; output finite; swap adoption reported via `StreamStats` |

## 6. Residual, documented limitations

* Reverb tails longer than 2 s are capped by `SEEK_PREROLL_MAX_FRAMES`
  (96,000 frames @ 48 kHz); reconstruction is approximate beyond that.
* Preview cannot match the offline convolver's acausal wet from sample 0 —
  accepted, architecture-level, not silently exempted (this document).
* WASAPI/real-device verification is **not** performed; all acceptance
  numbers are device-free (`render_into` / `fill_f32` headless) unless the
  physical device path is exercised explicitly.
