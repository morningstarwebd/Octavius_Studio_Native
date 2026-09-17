/**
 * tests/audio-limiter-fixtures.test.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase 4 (reviewer §15) — limiter verified against controlled fixtures, not
 * by ear. The SAME three vectors run against the native rack in Rust
 * (rack_pipeline_test.rs::test_limiter_fixture_*):
 *
 *   1. +6 dBFS input  / −6 dB ceiling → output ≤ ceiling (brickwall holds)
 *   2. −20 dBFS input / −6 dB ceiling → essentially NO gain reduction
 *   3. −3 dBFS input  / −6 dB ceiling → clear attenuation
 *
 * Plus the def-order contract: output gain sits BEFORE the brickwall (it must
 * never be able to push peaks past the ceiling after limiting).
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

const CEILING_LIN = Math.pow(10, -6 / 20); // 0.5012

// ─── Fixture 1: hot input (+6 dBFS) → brickwall holds the ceiling ──────────

test("F1: +6 dBFS input / −6 dB ceiling → output held at the ceiling", () => {
  const limiter = new (P().get("limiter-processor"))();
  sendParams(limiter, { ceilingDb: -6, thresholdDb: -6, lookaheadMs: 1, releaseMs: 50 });
  // +6 dBFS = amplitude 2.0 (beyond full scale, exactly the reviewer's vector).
  const { l, r } = sineBuffer(0.5, 2.0);
  const res = renderBlocks(limiter, chunk(l), chunk(r));
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.equal(classify(all), "signal");
  assert.ok(
    all.peak <= CEILING_LIN + 0.01,
    `output peak ${all.peakDb.toFixed(2)} dBFS must not exceed the −6 dB ceiling`
  );
  assert.ok(
    all.peak > CEILING_LIN - 0.05,
    "limiter limits toward the ceiling (not over-attenuating)"
  );
});

// ─── Fixture 2: quiet input (−20 dBFS) → transparent ────────────────────────

test("F2: −20 dBFS input / −6 dB ceiling → essentially no gain reduction", () => {
  const limiter = new (P().get("limiter-processor"))();
  sendParams(limiter, { ceilingDb: -6, thresholdDb: -6, lookaheadMs: 1 });
  // −20 dBFS = amplitude 0.1.
  const { l, r } = sineBuffer(0.5, 0.1);
  const res = renderBlocks(limiter, chunk(l), chunk(r));
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.ok(
    Math.abs(all.peak - 0.1) < 0.005,
    `quiet input passes untouched (0.1), got ${all.peak.toFixed(4)} (${(all.peakDb).toFixed(2)} dBFS)`
  );
  assert.equal(classify(all), "signal");
});

// ─── Fixture 3: mild over (−3 dBFS) → attenuation ───────────────────────────

test("F3: −3 dBFS input / −6 dB ceiling → clear attenuation", () => {
  const limiter = new (P().get("limiter-processor"))();
  sendParams(limiter, { ceilingDb: -6, thresholdDb: -6, lookaheadMs: 1 });
  // −3 dBFS = amplitude 0.708.
  const { l, r } = sineBuffer(0.5, 0.708);
  const res = renderBlocks(limiter, chunk(l), chunk(r));
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.ok(
    all.peak < 0.708 - 0.05,
    `−3 dBFS input must be attenuated, got ${all.peak.toFixed(4)} (${all.peakDb.toFixed(2)} dBFS)`
  );
  assert.ok(all.peak <= CEILING_LIN + 0.01, "attenuated output respects the ceiling");
});

// ─── Def order contract: output gain BEFORE the brickwall ───────────────────

test("def: limiter chain places outputGain BEFORE the limiter worklet; parity with native input-gain", () => {
  const def = loadDef();
  const params = { ...defDefaults(def), ceilingDb: -6, thresholdDb: -6, outputGainDb: 3 };
  const spec = def.buildChain!(params) as any;
  const ids = spec.nodes.map((n: any) => n.id);
  assert.ok(ids.indexOf("inGain") < ids.indexOf("limiter"), "inGain must precede the brickwall");
  // And the worklet's threshold is capped at the ceiling (def math).
  const limiterNode = spec.nodes.find((n: any) => n.id === "limiter");
  assert.ok((limiterNode.params.thresholdDb as number) <= (limiterNode.params.ceilingDb as number));
});

function loadDef(): any {
  // eslint-disable-next-line @typescript-eslint/no-var-requires
  return require("../src/features/editor/data/audio-effects").getAudioEffectDef("limiter");
}
function defDefaults(def: any): Record<string, unknown> {
  // eslint-disable-next-line @typescript-eslint/no-var-requires
  return require("../src/features/editor/data/audio-effects").defaultAudioParams(def);
}
