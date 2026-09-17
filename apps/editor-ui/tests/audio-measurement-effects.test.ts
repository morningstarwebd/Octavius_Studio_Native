/**
 * tests/audio-measurement-effects.test.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase 3 — Normalize / Loudness Normalize are measurement-driven, not Gain.
 * (reviewer §4–§8: "Don't judge Normalize by does it sound different from
 * Gain — prove the measurement is working with controlled vectors.")
 *
 * Vectors:
 *  - Peak normalize: inputs with peaks −12 dBFS and −3 dBFS normalize to the
 *    SAME target (−1 dBFS) with DIFFERENT applied gains (+11 / +2 dB).
 *  - Loudness normalize: two signals with the SAME peak but different
 *    spectral character (pure tone vs broadband) have DIFFERENT integrated
 *    LUFS → different corrections → both CONVERGE to the target LUFS while
 *    peaks stay controlled. That distinguishes it from Peak Normalize and
 *    from arbitrary Gain.
 *
 * All pure (measure functions + buildChain) — Node-runnable.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import { defaultAudioParams, getAudioEffectDef } from "../src/features/editor/data/audio-effects";
import { computeMeasurements } from "../src/features/editor/audio/measure/source-measure";

const SR = 48000;

function fixture(channels: Float32Array[]): any {
  return {
    numberOfChannels: channels.length,
    length: channels[0].length,
    sampleRate: SR,
    getChannelData: (ch: number) => channels[Math.min(ch, channels.length - 1)],
  };
}

function sine(seconds: number, amp: number, freq = 1000): Float32Array {
  const n = Math.round(seconds * SR);
  const out = new Float32Array(n);
  for (let i = 0; i < n; i++) out[i] = amp * Math.sin((2 * Math.PI * freq * i) / SR);
  return out;
}

/** Broadband-ish: incommensurate tones spread across the spectrum. */
function broadband(seconds: number, amp: number): Float32Array {
  const n = Math.round(seconds * SR);
  const out = new Float32Array(n);
  const freqs = [97, 331, 757, 1291, 2273, 4001, 7433, 11003];
  freqs.forEach((f, i) => {
    const w = amp / Math.sqrt(freqs.length);
    for (let k = 0; k < n; k++) out[k] += w * Math.sin((2 * Math.PI * f * k) / SR + i * 1.3);
  });
  return out;
}

function gainChainDb(kind: string, params: Record<string, unknown>): number {
  const def = getAudioEffectDef(kind)!;
  const spec = def.buildChain!({ ...defaultAudioParams(def), ...params }) as any;
  const gainNode = spec.nodes.find((n: any) => n.type === "gain");
  assert.ok(gainNode, `${kind} chain should contain a gain node`);
  return 20 * Math.log10(gainNode.params.gain);
}

function applyGainDb(ch: Float32Array, gainDb: number): Float32Array {
  const lin = Math.pow(10, gainDb / 20);
  return Float32Array.from(ch, (v) => v * lin);
}

// ─── Peak Normalize (reviewer §7) ───────────────────────────────────────────

test("P3 peak-normalize: peaks −12 and −3 dBFS both reach −1 dBFS with DIFFERENT gains", () => {
  const target = -1;
  const peakA = Math.pow(10, -12 / 20);
  const peakB = Math.pow(10, -3 / 20);
  const bufA = fixture([sine(0.5, peakA)]);
  const bufB = fixture([sine(0.5, peakB)]);

  const mA = computeMeasurements(bufA);
  const mB = computeMeasurements(bufB);
  assert.ok(Math.abs(mA.peakDb! - -12) < 0.05, `peak A measured ${mA.peakDb}`);
  assert.ok(Math.abs(mB.peakDb! - -3) < 0.05, `peak B measured ${mB.peakDb}`);

  const gainA = gainChainDb("normalize", { __measuredPeakDb: mA.peakDb, targetPeakDb: target });
  const gainB = gainChainDb("normalize", { __measuredPeakDb: mB.peakDb, targetPeakDb: target });
  assert.ok(Math.abs(gainA - 11) < 0.1, `gain A should be ≈ +11 dB, got ${gainA.toFixed(2)}`);
  assert.ok(Math.abs(gainB - 2) < 0.1, `gain B should be ≈ +2 dB, got ${gainB.toFixed(2)}`);
  assert.ok(Math.abs(gainA - gainB) > 1, `different inputs MUST produce different gains (${gainA.toFixed(2)} vs ${gainB.toFixed(2)})`);

  // Both outputs land at the target peak.
  const outA = applyGainDb(sine(0.5, peakA), gainA);
  const outB = applyGainDb(sine(0.5, peakB), gainB);
  const peakOutA = 20 * Math.log10(Math.max(...Array.from(outA, Math.abs)));
  const peakOutB = 20 * Math.log10(Math.max(...Array.from(outB, Math.abs)));
  assert.ok(Math.abs(peakOutA - target) < 0.1, `output A peak ${peakOutA.toFixed(2)} ≈ ${target} dBFS`);
  assert.ok(Math.abs(peakOutB - target) < 0.1, `output B peak ${peakOutB.toFixed(2)} ≈ ${target} dBFS`);
});

test("P3 peak-normalize: the measurement (not the target alone) decides the gain", () => {
  // Same target, NO measurement → documents the old preview bug (fixed +5 dB).
  const stale = gainChainDb("normalize", {});
  assert.ok(Math.abs(stale - 5) < 1e-6, "fallback default (−6 assumed) gives +5 dB — must not be the wired path");
  // With measurement the gain derives from the ACTUAL audio.
  const m = computeMeasurements(fixture([sine(0.5, Math.pow(10, -6 / 20))]));
  const real = gainChainDb("normalize", { __measuredPeakDb: m.peakDb, targetPeakDb: -1 });
  assert.ok(Math.abs(real - 5) < 0.1, "for a −6 dBFS source both paths agree — but only one is derived");
});

// ─── Loudness Normalize (reviewer §8) ───────────────────────────────────────

test("P3 loudness-normalize: same peak, different spectra → different LUFS corrections, converging to target", () => {
  const target = -14;
  // Same peak (0.5 ≈ −6 dBFS), very different crest factors.
  const toneBuf = fixture([sine(1.0, 0.5), sine(1.0, 0.5)]);
  const broadBuf = fixture([broadband(1.0, 0.5), broadband(1.0, 0.5)]);

  const mTone = computeMeasurements(toneBuf);
  const mBroad = computeMeasurements(broadBuf);
  assert.ok(
    Number.isFinite(mTone.lufs) && Number.isFinite(mBroad.lufs),
    "both signals must measure finite LUFS"
  );
  assert.ok(
    Math.abs(mTone.lufs! - mBroad.lufs!) > 1.5,
    `spectrally different signals at the same peak must measure different LUFS (tone ${mTone.lufs!.toFixed(1)} vs broadband ${mBroad.lufs!.toFixed(1)})`
  );

  const gainTone = gainChainDb("loudness-normalize", { __measuredLufs: mTone.lufs, targetLufs: target });
  const gainBroad = gainChainDb("loudness-normalize", { __measuredLufs: mBroad.lufs, targetLufs: target });
  assert.ok(Math.abs(gainTone - gainBroad) > 0.5, `different LUFS → different corrections (${gainTone.toFixed(2)} vs ${gainBroad.toFixed(2)})`);

  // Convergence: gain each input by its own correction and RE-MEASURE.
  const outTone = fixture([applyGainDb(sine(1.0, 0.5), gainTone), applyGainDb(sine(1.0, 0.5), gainTone)]);
  const outBroad = fixture([applyGainDb(broadband(1.0, 0.5), gainBroad), applyGainDb(broadband(1.0, 0.5), gainBroad)]);
  const outToneLufs = computeMeasurements(outTone).lufs!;
  const outBroadLufs = computeMeasurements(outBroad).lufs!;
  assert.ok(Math.abs(outToneLufs - target) < 0.2, `tone output ${outToneLufs.toFixed(2)} LUFS ≈ ${target}`);
  assert.ok(Math.abs(outBroadLufs - target) < 0.2, `broadband output ${outBroadLufs.toFixed(2)} LUFS ≈ ${target}`);

  // Peak behavior stays controlled (the safety limiter is the second stage).
  const peakAfter = 20 * Math.log10(Math.max(...Array.from(outTone.getChannelData(0), Math.abs)));
  assert.ok(peakAfter < -1, `corrected tone peak ${peakAfter.toFixed(1)} dBFS stays below ceiling headroom`);
});

test("P3 loudness-normalize: the measurement (not the target alone) decides the correction", () => {
  // No measurement → old fixed +4 dB (target −14 − assumed −18). Documented
  // as the legacy fallback, NOT the wired path.
  const stale = gainChainDb("loudness-normalize", {});
  assert.ok(Math.abs(stale - 4) < 1e-6);
  // A real −9.5 LUFS source gets a real −4.5 dB correction.
  const m = computeMeasurements(fixture([sine(1.0, 0.5), sine(1.0, 0.5)]));
  const real = gainChainDb("loudness-normalize", { __measuredLufs: m.lufs, targetLufs: -14 });
  assert.ok(Math.abs(real - (-14 - m.lufs!)) < 1e-6, "correction = target − measured");
});

// ─── Silence safety (finite guard) ──────────────────────────────────────────

test("P3: digital silence never compiles to an Inf gain", () => {
  const m = computeMeasurements(fixture([new Float32Array(SR), new Float32Array(SR)]));
  // measurePeak floors at −180 dB (finite); LUFS reports −Infinity.
  assert.ok(!Number.isFinite(m.lufs!), "LUFS of silence is −Inf → injection guard must skip it");
  assert.ok(m.peakDb! <= -170, `peak of silence floors near −180, got ${m.peakDb}`);
  // A −180 dBFS measurement is finite: raw = −1 −(−180) = +179 dB, but the
  // Max Boost clamp keeps the compiled gain finite (and silence stays silent).
  const gainDb = gainChainDb("normalize", { __measuredPeakDb: m.peakDb, targetPeakDb: -1 });
  assert.ok(Number.isFinite(gainDb) && gainDb <= 24.001, `boost clamp keeps gain finite: ${gainDb.toFixed(1)} dB`);
  // LUFS −Inf is NOT injected: the def falls back to its default (finite).
  const def = getAudioEffectDef("loudness-normalize")!;
  const spec = def.buildChain!({ ...defaultAudioParams(def), targetLufs: -14 }) as any;
  const gainNode = spec.nodes.find((n: any) => n.type === "gain");
  assert.ok(Number.isFinite(gainNode.params.gain) && gainNode.params.gain > 0, "fallback gain is finite");
});
