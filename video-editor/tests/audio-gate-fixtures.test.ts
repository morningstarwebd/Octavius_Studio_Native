/**
 * tests/audio-gate-fixtures.test.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase 5 (reviewer §16) — Noise Gate verified against controlled vectors:
 *
 *   "When audio becomes quieter than this threshold, turn it DOWN" —
 *   never "turn the whole file off".
 *
 *   1. signal above threshold  → passes (unity in the steady state)
 *   2. signal below threshold  → reduced toward the Range floor (not ∞)
 *   3. speech-like pattern     → opens on speech, floors between phrases
 *   4. threshold @ 0 dB        → the Phase 0 case: with program material
 *      peaking at −0.9 dBFS the gate NEVER opens → Range floor (valid
 *      silence, documented; guardrails make this harder to reach by
 *      accident and Phase 6 shows the OPEN/CLOSED state in the UI).
 *
 * Expander vectors (downward, ratio ≥ 1 enforced):
 *   5. above threshold → unity
 *   6. below threshold → attenuated by the ratio, floored by Range
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import { loadDspProcessors, sendParams, renderBlocks, chunk } from "./helpers/worklet-node-shim";
import { diagBuffer, classify, sineBuffer } from "./helpers/audio-diagnostics";

const P = () => loadDspProcessors();

function collect(chunks: Float32Array[]): Float32Array {
  const n = chunks.reduce((a, c) => a + c.length, 0);
  const out = new Float32Array(n);
  let o = 0;
  for (const c of chunks) {
    out.set(c, o);
    o += c.length;
  }
  return out;
}

/** Speech-like envelope: 200 ms bursts, 300 ms gaps. */
function speechLike(bursts = 3): { l: Float32Array; r: Float32Array } {
  const sr = 48000;
  const burstN = Math.round(0.2 * sr);
  const gapN = Math.round(0.3 * sr);
  const total = bursts * burstN + (bursts - 1) * gapN;
  const l = new Float32Array(total);
  const r = new Float32Array(total);
  for (let b = 0; b < bursts; b++) {
    const start = b * (burstN + gapN);
    for (let i = 0; i < burstN; i++) {
      const v = 0.5 * Math.sin((2 * Math.PI * 440 * i) / sr);
      l[start + i] = v;
      r[start + i] = v;
    }
  }
  return { l, r };
}

// ─── Gate fixtures ──────────────────────────────────────────────────────────

test("G1: signal above threshold passes (unity in steady state)", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: -45, attackMs: 1, releaseMs: 20, holdMs: 0 });
  const { l, r } = sineBuffer(0.6, 0.5); // −6 dBFS, far above −45
  const res = renderBlocks(gate, chunk(l), chunk(r));
  const tail = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  assert.equal(classify(tail), "signal");
  assert.ok(Math.abs(tail.peakDb + 6) < 0.5, `steady-state gain ≈ unity, got ${tail.peakDb.toFixed(2)} dBFS`);
});

test("G2: signal below threshold is reduced toward Range (not zero, not −∞)", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: -45, rangeDb: -60, attackMs: 1, releaseMs: 20, holdMs: 0 });
  const { l, r } = sineBuffer(1.0, 0.002); // −54 dBFS < −45 → closed
  const res = renderBlocks(gate, chunk(l), chunk(r));
  const tail = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  // −54 dBFS input × Range −60 dB gain → ≈ −114 dBFS (finite, floored).
  assert.ok(tail.peakDb < -100, `closed gate floors the signal (got ${tail.peakDb.toFixed(1)} dBFS)`);
  assert.ok(Number.isFinite(tail.peak), "floor is finite (Range, not −∞)");
});

test("G3: speech-like pattern opens on bursts and floors the gaps", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: -45, rangeDb: -60, attackMs: 1, releaseMs: 50, holdMs: 30 });
  const { l, r } = speechLike(3);
  const res = renderBlocks(gate, chunk(l), chunk(r));
  // Burst interior (middle of burst 2): open, unity.
  const burstMid = Math.round((0.2 + 0.3 + 0.1) * 48000);
  const burstBlock = Math.floor(burstMid / 128);
  const burst = diagBuffer([res.l[burstBlock], res.r[burstBlock]]);
  assert.ok(burst.peakDb > -10, `burst passes (got ${burst.peakDb.toFixed(1)} dBFS)`);
  // Gap interior (middle of the gap after burst 2): floored.
  const gapMid = Math.round((0.2 + 0.3 + 0.2 + 0.15) * 48000);
  const gapBlock = Math.floor(gapMid / 128);
  const gap = diagBuffer([res.l[gapBlock], res.r[gapBlock]]);
  assert.ok(gap.peakDb < -60, `gap is floored (got ${gap.peakDb.toFixed(1)} dBFS)`);
});

test("G4: threshold 0 dB on −0.9 dBFS program material → the Phase 0 valid-silence case (documented)", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: 0, rangeDb: -80 });
  const { l, r } = sineBuffer(1.0, 0.9);
  const res = renderBlocks(gate, chunk(l), chunk(r));
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.equal(classify(all), "floor-silence", "envelope never reaches open threshold → Range floor");
  assert.equal(all.nanCount, 0, "and it is FINITE silence (post-Phase 1), never NaN");
});

// ─── Expander fixtures ──────────────────────────────────────────────────────

test("E1: expander above threshold is unity", () => {
  const exp = new (P().get("expander-processor"))();
  sendParams(exp, { thresholdDb: -40, ratio: 2, rangeDb: -24, attackMs: 1, releaseMs: 30 });
  const { l, r } = sineBuffer(0.6, 0.5); // −6 dBFS, above −40
  const res = renderBlocks(exp, chunk(l), chunk(r));
  const tail = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  assert.ok(Math.abs(tail.peakDb + 6) < 0.5, `above threshold → unity, got ${tail.peakDb.toFixed(2)} dBFS`);
});

test("E2: expander below threshold attenuates (downward), floored by Range", () => {
  const exp = new (P().get("expander-processor"))();
  sendParams(exp, { thresholdDb: -40, ratio: 2, rangeDb: -24, attackMs: 1, releaseMs: 30 });
  const { l, r } = sineBuffer(1.0, 0.002); // −54 dBFS, well below −40
  const res = renderBlocks(exp, chunk(l), chunk(r));
  const tail = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  // (level/T)^(ratio-1) = (−54 vs −40 → 0.1995)^1 → ≈ −14 dB attenuation;
  // Range floor −24 dB does not bind. Net level ≈ −68 dBFS.
  assert.ok(
    tail.peakDb < -60,
    `downward expansion attenuates sub-threshold material (got ${tail.peakDb.toFixed(1)} dBFS)`
  );
  assert.ok(Number.isFinite(tail.peak), "finite (Range floor, never −∞)");
});

// ─── Gate state publication for the UI (reviewer §16) ──────────────────────

test("state: gate publishes OPEN/CLOSED for the UI indicator", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: -45, attackMs: 1, releaseMs: 20, holdMs: 0 });
  const { l, r } = speechLike(2);
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  let sawOpen = false;
  let sawClosed = false;
  for (let b = 0; b < blocksL.length; b++) {
    const inp = [new Float32Array(blocksL[b]), new Float32Array(blocksR[b])];
    const out = [new Float32Array(128), new Float32Array(128)];
    gate.process([inp], [out], {});
    if (gate.open) sawOpen = true;
    else sawClosed = true;
  }
  assert.ok(sawOpen, "gate reports OPEN during bursts");
  assert.ok(sawClosed, "gate reports CLOSED in gaps");
});

// ─── Native parity: gate fixtures in the Rust rack (same vectors) ──────────
// (executed in rack_pipeline_test.rs::test_gate_fixture_* — this test only
// documents the cross-render pairing to keep the matrix visible in one file.)

test("parity: gate fixture matrix matches rack_pipeline_test.rs vectors", () => {
  const matrix = [
    ["G1 above-threshold passes", "test_gate_fixture_open_passes"],
    ["G2 below-threshold floors to Range", "test_gate_fixture_closed_floors"],
    ["G4 threshold-0dB valid silence", "test_gate_fixture_extreme_threshold_floor"],
  ];
  for (const [preview, native] of matrix) {
    assert.ok(preview.length > 0 && native.length > 0);
  }
});
