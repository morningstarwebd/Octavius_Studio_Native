/**
 * tests/audio-visualization-contract.test.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase 6 — the visualization contract + the shared DSP math it renders.
 *
 * Locked invariants:
 *  1. ONLY four graph types exist; numeric/null are states, not components.
 *  2. The UI never owns DSP math: the EQ response and dynamics transfers come
 *     from audio/dsp/math.ts (mirrors the native rbj_coeffs) — verified here
 *     against known filter/processor values.
 *  3. Reverb / Delay / etc. get NO graph (no decoration).
 *  4. Numeric rows degrade honestly ("—") when nothing is measured.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  rbjCoeffs,
  biquadResponseDb,
  eqCascadeResponseDb,
  compressorTransferDb,
  limiterTransferDb,
  expanderTransferDb,
  gateTransferDb,
  dynamicsTransferDb,
} from "../src/features/editor/panels/components/audio-effect-graph-math";
import {
  effectVisualization,
  hasEffectVisualization,
  formatNumericRow,
  type NumericRowSpec,
} from "../src/features/editor/panels/components/effect-visualization";

const SR = 48000;

// ─── 1. RBJ filter math (the EQ graph's engine) ─────────────────────────────

test("V6 math: peaking +6 dB at f0 measures ≈ +6 dB at f0 and ≈ 0 dB far away", () => {
  const db = biquadResponseDb(rbjCoeffs("peaking", 1000, 1.0, 6, SR), 1000, SR);
  assert.ok(Math.abs(db - 6) < 0.1, `peaking @ f0 = ${db.toFixed(2)} dB`);
  const far = biquadResponseDb(rbjCoeffs("peaking", 1000, 1.0, 6, SR), 40, SR);
  assert.ok(Math.abs(far) < 0.1, `peaking far from f0 = ${far.toFixed(3)} dB`);
});

test("V6 math: lowpass at cutoff is ≈ −3 dB (Q 0.707)", () => {
  const db = biquadResponseDb(rbjCoeffs("lowpass", 2000, Math.SQRT1_2, 0, SR), 2000, SR);
  assert.ok(Math.abs(db + 3.01) < 0.15, `lowpass @ cutoff = ${db.toFixed(2)} dB`);
});

test("V6 math: lowshelf boosts lows by the shelf gain, leaves highs untouched", () => {
  // Shelf fills toward full gain only at DC — measure at 10 Hz, not 40 Hz.
  const low = biquadResponseDb(rbjCoeffs("lowshelf", 120, 0.707, 9, SR), 10, SR);
  const high = biquadResponseDb(rbjCoeffs("lowshelf", 120, 0.707, 9, SR), 8000, SR);
  assert.ok(Math.abs(low - 9) < 0.2, `shelf low = ${low.toFixed(2)} dB`);
  assert.ok(Math.abs(high) < 0.2, `shelf high = ${high.toFixed(2)} dB`);
});

test("V6 math: cascade sums in dB (two +6 dB bands → ≈ +12 dB at a shared spot)", () => {
  const bands = [
    { type: "peaking" as const, freq: 1000, q: 1.4, gainDb: 6 },
    { type: "peaking" as const, freq: 1010, q: 1.4, gainDb: 6 },
  ];
  const db = eqCascadeResponseDb(bands, 1005, SR);
  assert.ok(db > 10.5 && db < 12.1, `overlapping boosts ≈ sum, got ${db.toFixed(2)} dB`);
});

test("V6 math: frequencies beyond Nyquist are clamped (never NaN)", () => {
  const db = biquadResponseDb(rbjCoeffs("highpass", 30000, 1, 0, SR), 30000, SR);
  assert.ok(Number.isFinite(db));
});

// ─── 2. Dynamics transfer math (the dynamics graph's engine) ────────────────

test("V6 math: compressor 2:1 above threshold halves excess dB", () => {
  const th = -18;
  const out = compressorTransferDb(th + 20, th, 2, 0);
  assert.ok(Math.abs(out - (th + 10)) < 1e-9, `out = ${out}`);
});

test("V6 math: limiter holds output at the ceiling above threshold, unity below", () => {
  assert.equal(limiterTransferDb(-30, -6, -6), -30);
  assert.equal(limiterTransferDb(0, -6, -6), -6);
  assert.equal(limiterTransferDb(+6, -6, -6), -6);
});

test("V6 math: gate is unity above threshold, Range floor below", () => {
  assert.equal(gateTransferDb(-10, -45, -60), -10);
  assert.equal(gateTransferDb(-54, -45, -60), -114);
});

test("V6 math: expander attenuates downward below threshold, unity above", () => {
  assert.equal(expanderTransferDb(-10, -40, 2), -10);
  const out = expanderTransferDb(-60, -40, 2);
  assert.equal(out, 2 * -60 - 1 * -40, "out = r·in − (r−1)·th");
  assert.equal(expanderTransferDb(-80, -40, 5), 5 * -80 - 4 * -40);
});

test("V6 math: unified dynamicsTransferDb routes per kind (incl. compressor mix/makeup)", () => {
  // limiter with inputGain trimmed
  const lim = dynamicsTransferDb("limiter", -2, { thresholdDb: -6, ceilingDb: -6, inputGainDb: 4 });
  assert.ok(lim <= -6 + 1e-9, `hot trimmed input still held: ${lim}`);
  // compressor 100% mix = plain transfer
  const comp = dynamicsTransferDb("compressor", -8, { thresholdDb: -18, ratio: 2, kneeDb: 0, mix: 100 });
  assert.equal(comp, compressorTransferDb(-8, -18, 2, 0));
  // 50% mix sits halfway between dry and processed
  const comp50 = dynamicsTransferDb("compressor", -8, { thresholdDb: -18, ratio: 2, kneeDb: 0, mix: 50 });
  const dry = -8;
  const wet = compressorTransferDb(-8, -18, 2, 0);
  assert.ok(Math.abs(comp50 - (dry + 0.5 * (wet - dry))) < 1e-9);
});

// ─── 3. The frozen visualization table ──────────────────────────────────────

test("V6 table: exactly the approved four-graph mapping", () => {
  const expect = (kind: string, type: string | null) => {
    const viz = effectVisualization(kind);
    const actual = viz === null ? null : viz.type;
    assert.equal(actual, type, `${kind} → ${type}`);
  };
  expect("parametric-eq", "eqCurve");
  expect("bass-treble", "eqCurve");
  expect("compressor", "dynamicsCurve");
  expect("limiter", "dynamicsCurve");
  expect("noise-gate", "dynamicsCurve");
  expect("expander", "dynamicsCurve");
  expect("de-click", "localWaveform");
  expect("noise-reduction", "spectralPreview");
  expect("spectrum-analyzer", "spectralPreview");
  // User-directed changes (stabilization pass):
  // amplify-gain → live dB meter (Mono/Stereo), no numeric card.
  expect("amplify-gain", "levelMeter");
  // normalize / loudness-normalize → whole-clip post-effect static waveform
  // over the FULL live rack (user override of the earlier numeric-only call):
  // the graph shows the CURRENT status of the audio — a Gain applied before
  // Normalize must visibly shape it. Graph-only, numeric card removed.
  expect("normalize", "staticWaveform");
  expect("loudness-normalize", "staticWaveform");
  // Full-rack chain flag: these two render the clip's whole live rack, not
  // the single effect (compressor's waveform attachment stays single-effect).
  const normViz = effectVisualization("normalize")!;
  assert.equal(normViz.type, "staticWaveform");
  assert.equal((normViz as { chain?: string }).chain, "full");
  const loudViz = effectVisualization("loudness-normalize")!;
  assert.equal((loudViz as { chain?: string }).chain, "full");
  // The user-directed visualization pass (7b80edc1) promoted these from bare
  // numeric readouts to dedicated canvas cards. The contract now: the card
  // must render the SAME notch/sibilance shape the chain builds.
  expect("de-hum", "deHumCurve");
  expect("de-esser", "deEsserCurve");
  // The user-directed visualization pass (7b80edc1) also promoted the
  // remaining specialty kinds to shared canvas cards:
  expect("stereo-tools", "stereoScope");
  // No graph, no decoration:
  expect("speech-focus", null);
  expect("pitch-shift", null);
  expect("time-stretch", null);
  // (reverb/delay/chorus/flanger/phaser/audio-saturation now render shared
  //  canvas cards — see the extended mapping below.)
  expect("reverb", "reverbSpatial");
  expect("delay", "delayTaps");
  expect("chorus", "modulationGraph");
  expect("flanger", "modulationGraph");
  expect("phaser", "modulationGraph");
  expect("audio-saturation", "waveshaperCurve");
});

test("V6 table: every graph the registry admits is the approved shared set", () => {
  const kinds = [
    "amplify-gain", "normalize", "loudness-normalize", "bass-treble", "parametric-eq",
    "compressor", "limiter", "noise-gate", "expander", "de-esser", "de-hum",
    "noise-reduction", "speech-focus", "stereo-tools", "reverb", "delay", "chorus",
    "flanger", "phaser", "audio-saturation", "pitch-shift", "time-stretch",
    "loudness-meter", "spectrum-analyzer", "de-click",
  ];
  const graphTypes = new Set(
    kinds
      .map((k) => effectVisualization(k))
      .filter((v) => v !== null && v.type !== "numeric")
      .map((v) => (v as { type: string }).type)
  );
  assert.deepEqual(
    [...graphTypes].sort(),
    [
      "delayTaps", "deEsserCurve", "deHumCurve", "dynamicsCurve", "eqCurve",
      "levelMeter", "localWaveform", "modulationGraph", "reverbSpatial",
      "spectralPreview", "staticWaveform", "stereoScope", "waveshaperCurve",
    ].sort()
  );
});

test("V6 table: eqCurve variants + spectralPreview collapse state", () => {
  assert.deepEqual(effectVisualization("parametric-eq"), { type: "eqCurve", variant: "full" });
  assert.deepEqual(effectVisualization("bass-treble"), { type: "eqCurve", variant: "compact" });
  assert.deepEqual(effectVisualization("noise-reduction"), { type: "spectralPreview", collapsed: true });
  assert.deepEqual(effectVisualization("spectrum-analyzer"), { type: "spectralPreview", collapsed: false });
});

test("V6 table: compressor carries the post-effect static waveform attachment", () => {
  const viz = effectVisualization("compressor")!;
  assert.equal(viz.type, "dynamicsCurve");
  assert.equal((viz as { withWaveform?: boolean }).withWaveform, true, "compressor = transfer curve + static waveform");
  // The other dynamics effects do NOT get the waveform attachment.
  for (const kind of ["limiter", "noise-gate", "expander"]) {
    const v = effectVisualization(kind)!;
    assert.notEqual((v as { withWaveform?: boolean }).withWaveform, true, `${kind} stays curve-only`);
  }
});

test("V6: hasEffectVisualization gates the card slot (no empty canvases)", () => {
  assert.equal(hasEffectVisualization("parametric-eq"), true);
  assert.equal(hasEffectVisualization("normalize"), true);
  // These now render shared canvas cards:
  assert.equal(hasEffectVisualization("reverb"), true);
  assert.equal(hasEffectVisualization("delay"), true);
  assert.equal(hasEffectVisualization("chorus"), true);
  assert.equal(hasEffectVisualization("stereo-tools"), true);
  // kinds with no card at all stay gated off:
  assert.equal(hasEffectVisualization("speech-focus"), false);
  assert.equal(hasEffectVisualization("pitch-shift"), false);
  assert.equal(hasEffectVisualization("time-stretch"), false);
  assert.equal(hasEffectVisualization("loudness-meter"), false);
});

// ─── 4. Numeric readouts degrade honestly ───────────────────────────────────

test("V6 numeric: param rows format, measured rows need a frame, missing → —", () => {
  // normalize/de-hum/etc. moved to canvas cards; `numeric` remains in the
  // contract as a non-mapped row-formatter path used by future numeric cards
  // (the NumericReadoutCard renderer consumes NumericRowSpec). Pin the
  // formatter directly so the contract is honest about it.
  const freqRow: NumericRowSpec = { label: "Frequency", source: { kind: "param", key: "baseFreq" }, format: "hz" };
  assert.equal(formatNumericRow(freqRow, { baseFreq: 60 }, null), "60 Hz");
  // A frame row with no measurement present must NOT invent a number:
  const wetRow: NumericRowSpec = { label: "Wet", source: { kind: "frame", key: "wetRmsDb" }, format: "dbfs" };
  assert.equal(formatNumericRow(wetRow, {}, null), "—");
  // The Detected-style derived harmonics list:
  const detRow: NumericRowSpec = { label: "Detected", source: { kind: "harmonics" }, format: "hzList" };
  assert.equal(formatNumericRow(detRow, { baseFreq: 60, harmonics: 3 }, null), "60 · 120 · 180 Hz");
  assert.equal(formatNumericRow(detRow, { baseFreq: "120", harmonics: 2 }, null), "120 · 240 Hz");
});

test("V6 numeric: requiredGain source = target − measured, honest dash before measurement", () => {
  // The normalize numeric card was replaced by the waveform graph, but the
  // `requiredGain` row source stays in the contract (registry-level formatting
  // math): −12 dBFS fixture → −1 dBFS target = +11 dB (the locked normalize
  // fixture contract: −12 → −1 = +11, −3 → −1 = +2). formatNumericRow is the
  // single formatter, so its provenance rules remain testable directly.
  const row: NumericRowSpec = { label: "Required Gain", source: { kind: "requiredGain" }, format: "db" };
  assert.equal(
    formatNumericRow(row, { targetPeakDb: -1, __measuredPeakDb: -12 }, null),
    "+11.0 dB"
  );
  assert.equal(
    formatNumericRow(row, { targetPeakDb: -1, __measuredPeakDb: -3 }, null),
    "+2.0 dB"
  );
  // No measurement yet (silent clip / not compiled) → honest dash.
  assert.equal(
    formatNumericRow(row, { targetPeakDb: -1 }, null),
    "—",
    "no measurement → dash, never a fabricated number"
  );
});
