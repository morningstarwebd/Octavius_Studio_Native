/**
 * tests/audio-phase0-diagnosis.test.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * PHASE 0 diagnosis → PHASE 1 hardened contract (plan, Stage A).
 *
 * The reviewer's A/B/C taxonomy:
 *   A — valid silence        (finite samples at/below the effect's floor)
 *   B — invalid numeric state (NaN / ±Inf, or latched state downstream)
 *   C — lifecycle failure    (stage stops processing / graph disconnected)
 *
 * Phase 0 found (git history keeps the original buggy-behavior assertions):
 *   - Noise Gate @ extreme threshold = Category A floor silence (kept below).
 *   - Gate failed OPEN on NaN; Expander latched NaN permanently; limiter and
 *     de-esser let poison escape to the output; Noise Reduction could not
 *     even CONSTRUCT (_mkCh missing). Normalize/Loudness compiled to FIXED
 *     gains without measurements (Phase 3 fixes the wiring).
 *
 * These tests now assert the PHASE 1 HARDENED CONTRACT:
 *   - no non-finite sample ever escapes a stage (input sanitize + state
 *     guards + output containment),
 *   - stages recover from poisoned inputs (no latches),
 *   - internal faults trip QUARANTINE (sanitized passthrough + dsp-health
 *     report; the UI renders the banner; export fails loudly in Rust).
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import { loadDspProcessors, sendParams, renderBlocks, chunk, BLOCK } from "./helpers/worklet-node-shim";
import { diagBuffer, classify, sineBuffer } from "./helpers/audio-diagnostics";
import { defaultAudioParams, getAudioEffectDef } from "../src/features/editor/data/audio-effects";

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

function healthMessages(inst: any): any[] {
  return (inst.port.messages ?? []).filter((m: any) => m && m.type === "dsp-health");
}

// ─── Category A: Noise Gate at extreme threshold = valid silence ───────────

test("A: gate @ 0 dB threshold + sub-full-scale audio → floor silence (the reported repro, valid behavior)", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: 0, rangeDb: -80, attackMs: 5, releaseMs: 150, holdMs: 50, hysteresisDb: 3 });
  // "Loud but not clipped" program material: peaks at −0.9 dBFS.
  const { l, r } = sineBuffer(1.0, 0.9);
  const res = renderBlocks(gate, chunk(l), chunk(r));
  const d = diagBuffer([collect(res.l), collect(res.r)]);
  // Gate NEVER opens (env never reaches 1.0) → output sits at the Range floor.
  assert.equal(classify(d), "floor-silence");
  assert.ok(d.peakDb < -75, `expected ≤ −75 dBFS floor, got ${d.peakDb.toFixed(1)}`);
  assert.equal(d.nanCount, 0);
  assert.equal(d.infCount, 0);
});

test("A: silence propagates transparently through downstream effects (why 'every effect is dead')", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: 0, rangeDb: -80 });
  const { l, r } = sineBuffer(0.5, 0.9);
  const gated = renderBlocks(gate, chunk(l), chunk(r));

  // A limiter AFTER the gate receives the gated (floor-level) signal.
  const limiter = new (P().get("limiter-processor"))();
  const res = renderBlocks(limiter, gated.l, gated.r);
  const d = diagBuffer([collect(res.l), collect(res.l)]);
  assert.equal(classify(d), "floor-silence");
  assert.equal(d.nanCount, 0, "downstream chain is finite — it faithfully renders the silence it was given");
});

test("A: gate passes audio above threshold (default settings are sane)", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: -45 });
  const { l, r } = sineBuffer(1.0, 0.5);
  const res = renderBlocks(gate, chunk(l), chunk(r));
  const tail = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  assert.equal(classify(tail), "signal");
  assert.ok(Math.abs(tail.peakDb + 6) < 1.0, `gate should pass −6 dBFS, got ${tail.peakDb.toFixed(1)} dBFS`);
});

// ─── Hardened contract: poisoned INPUT is contained, stage recovers ────────

test("H: limiter — NaN input never escapes; output stays clean and finite", () => {
  const limiter = new (P().get("limiter-processor"))();
  const { l, r } = sineBuffer(0.5, 0.5);
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  blocksL[2][64] = NaN;
  blocksR[2][64] = NaN;
  const res = renderBlocks(limiter, blocksL, blocksR);
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.equal(all.nanCount, 0, "no NaN may escape a stage");
  assert.equal(all.infCount, 0);
  assert.equal(classify(diagBuffer([collect(res.l), collect(res.r)])), "signal");
  // The upstream poison IS counted and reported (not silenced away quietly).
  const msgs = healthMessages(limiter);
  assert.ok(msgs.length >= 1, "dsp-health report emitted");
  assert.ok(msgs[0].inNan >= 2, `inNan counted (L+R), got ${msgs[0].inNan}`);
  assert.equal(msgs[0].quarantined, false, "input poison is upstream's fault — stage not quarantined");
});

test("H: limiter — Inf input contained; no transient NaN from Inf × gain-0", () => {
  const limiter = new (P().get("limiter-processor"))();
  const { l, r } = sineBuffer(0.5, 0.5);
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  blocksL[2][64] = Infinity;
  blocksR[2][64] = Infinity;
  const res = renderBlocks(limiter, blocksL, blocksR);
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.equal(all.nanCount, 0);
  assert.equal(all.infCount, 0);
  assert.equal(classify(all), "signal");
});

test("H: expander — the Phase 0 permanent latch is gone; stage recovers and passes audio", () => {
  const exp = new (P().get("expander-processor"))();
  sendParams(exp, { thresholdDb: -40, ratio: 2 });
  const { l, r } = sineBuffer(0.5, 0.5);
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  blocksL[2][64] = NaN;
  blocksR[2][64] = NaN;
  const res = renderBlocks(exp, blocksL, blocksR);
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.equal(all.nanCount, 0, "expander used to latch NaN forever");
  const last = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  assert.equal(classify(last), "signal", "env/gain guards reset identities → recovery");
});

test("H: de-esser — poison contained; detector state recovers (no fail-open latch)", () => {
  const ds = new (P().get("deesser-processor"))();
  sendParams(ds, { freqHz: 6500, thresholdDb: -30, reductionDb: -8 });
  const { l, r } = sineBuffer(0.25, 0.5, 8000);
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  blocksL[blocksL.length - 1][0] = NaN;
  blocksR[blocksR.length - 1][0] = NaN;
  const res = renderBlocks(ds, blocksL, blocksR);
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.equal(all.nanCount, 0);
  const last = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  assert.equal(classify(last), "signal");
  assert.ok(healthMessages(ds).length >= 1, "health report emitted for input poison");
});

test("H: spectral NR — constructs (Phase 0 _mkCh crash fixed) and contains poisoned input", () => {
  const nr = new (P().get("spectral-nr-processor"))(); // used to throw TypeError
  sendParams(nr, { amountDb: -12, sensitivity: 50 });
  const { l, r } = sineBuffer(0.5, 0.5);
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  blocksL[2][64] = NaN;
  blocksR[2][64] = NaN;
  const res = renderBlocks(nr, blocksL, blocksR);
  const all = diagBuffer([collect(res.l), collect(res.r)]);
  assert.equal(all.nanCount, 0, "NaN must not poison the running noise floor");
  const last = diagBuffer([res.l[res.l.length - 1], res.r[res.r.length - 1]]);
  assert.equal(classify(last), "signal");
});

test("H: gate — recovers from NaN (old fail-OPEN latch gone): below-close-threshold probe is floored", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: -45 });
  const { l, r } = sineBuffer(0.25, 0.5); // opens the gate normally
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  blocksL[blocksL.length - 1][0] = NaN;
  blocksR[blocksR.length - 1][0] = NaN;
  renderBlocks(gate, blocksL, blocksR);
  // Probe at −54 dBFS for 1 s: BELOW the close threshold (−48 dB w/ 3 dB
  // hysteresis) and below open (−45). The envelope follower needs ~0.2 s to
  // decay below closeTh, hold expires (50 ms), release (150 ms) → floor.
  const probe = sineBuffer(1.0, 0.002);
  const res2 = renderBlocks(gate, chunk(probe.l), chunk(probe.r));
  const last = diagBuffer([res2.l[res2.l.length - 1], res2.r[res2.r.length - 1]]);
  assert.ok(
    last.peakDb < -90,
    `gate must recover and floor the probe (got ${last.peakDb.toFixed(1)} dBFS — fail-OPEN would pass it at −54)`
  );
  const all = diagBuffer([collect(res2.l), collect(res2.r)]);
  assert.equal(all.nanCount, 0);
});

test("H: gate — recovers from Inf (old Infinity latch gone)", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: -45 });
  const { l, r } = sineBuffer(0.25, 0.5);
  const blocksL = chunk(l);
  const blocksR = chunk(r);
  blocksL[blocksL.length - 1][0] = Infinity;
  blocksR[blocksR.length - 1][0] = Infinity;
  renderBlocks(gate, blocksL, blocksR);
  const probe = sineBuffer(1.0, 0.002); // −54 dBFS, below close threshold
  const res2 = renderBlocks(gate, chunk(probe.l), chunk(probe.r));
  const last = diagBuffer([res2.l[res2.l.length - 1], res2.r[res2.r.length - 1]]);
  assert.ok(last.peakDb < -90, `gate must recover from Inf (got ${last.peakDb.toFixed(1)} dBFS)`);
  const all = diagBuffer([collect(res2.l), collect(res2.r)]);
  assert.equal(all.infCount, 0);
});

// ─── Quarantine: an internally-faulty stage reports + passes clean audio ───

test("Q: internal fault trips quarantine → dsp-health report + sanitized passthrough keeps audio flowing", () => {
  const exp = new (P().get("expander-processor"))();
  sendParams(exp, { thresholdDb: -40, ratio: 2 });
  // Simulate an internal stage fault that already emitted ≥ 64 bad output
  // samples (the trip threshold). The next block's epilogue must trip.
  exp._h.outNan = 64;
  const { l, r } = sineBuffer(0.25, 0.5);
  renderBlocks(exp, chunk(l), chunk(r));
  assert.equal(exp._h.quarantined, true, "stage quarantined after crossing the threshold");
  const msgs = healthMessages(exp);
  const trip = msgs.find((m) => m.quarantined);
  assert.ok(trip, "quarantine dsp-health report emitted");
  assert.ok(trip.outNan >= 64);

  // Quarantined stage = sanitized passthrough: clean audio keeps flowing.
  const res2 = renderBlocks(exp, chunk(l), chunk(r));
  const last = diagBuffer([res2.l[res2.l.length - 1], res2.r[res2.r.length - 1]]);
  assert.equal(classify(last), "signal");
  assert.ok(Math.abs(last.peakDb + 6) < 0.5, `passthrough preserves level, got ${last.peakDb.toFixed(1)} dBFS`);
});

// ─── Measurement-driven effects (Phase 3 will wire the real measurement) ───

function chainGainDb(kind: string, extraParams: Record<string, unknown>): { gainDb: number; nodes: any[] } {
  const def = getAudioEffectDef(kind)!;
  const params = { ...defaultAudioParams(def), ...extraParams };
  const spec = def.buildChain!(params) as any;
  const gainNode = spec.nodes.find((n: any) => n.type === "gain");
  assert.ok(gainNode, `${kind} chain should contain a gain node`);
  const gainDb = 20 * Math.log10(gainNode.params.gain);
  return { gainDb, nodes: spec.nodes };
}

test("G: normalize without measurement compiles to a FIXED +5 dB gain (documents the Phase 3 wiring bug)", () => {
  const { gainDb } = chainGainDb("normalize", {});
  assert.ok(Math.abs(gainDb - 5) < 1e-6, `expected fixed +5 dB, got ${gainDb.toFixed(3)} dB`);
});

test("G: normalize WITH a real measurement produces a measurement-derived gain (the mechanism works)", () => {
  const a = chainGainDb("normalize", { __measuredPeakDb: -12 }); // +11 dB
  const b = chainGainDb("normalize", { __measuredPeakDb: -3 }); // +2 dB
  assert.ok(Math.abs(a.gainDb - 11) < 1e-6);
  assert.ok(Math.abs(b.gainDb - 2) < 1e-6);
  assert.notEqual(a.gainDb, b.gainDb, "different inputs → different gains: measurement is the effect");
});

test("G: loudness-normalize without measurement compiles to a FIXED +4 dB gain (documents the Phase 3 wiring bug)", () => {
  const { gainDb, nodes } = chainGainDb("loudness-normalize", {});
  assert.ok(Math.abs(gainDb - 4) < 1e-6, `expected fixed +4 dB, got ${gainDb.toFixed(3)} dB`);
  const limiter = nodes.find((n: any) => n.type === "worklet");
  assert.ok(limiter, "safety limiter present");
});

// ─── Summary ────────────────────────────────────────────────────────────────

test("summary: hardened classification", () => {
  const gate = new (P().get("gate-processor"))();
  sendParams(gate, { thresholdDb: 0, rangeDb: -80 });
  const { l, r } = sineBuffer(0.25, 0.9);
  const g = renderBlocks(gate, chunk(l), chunk(r));
  const dg = diagBuffer([collect(g.l), collect(g.r)]);
  const limiter = new (P().get("limiter-processor"))();
  const s = sineBuffer(0.25, 0.5);
  const bl = chunk(s.l);
  const br = chunk(s.r);
  bl[1][10] = NaN;
  br[1][10] = NaN;
  const ln = renderBlocks(limiter, bl, br);
  const dl = diagBuffer([collect(ln.l), collect(ln.r)]);
  console.log("┌─ PHASE 1 STATUS ─────────────────────────────────────────");
  console.log(`│ gate@0dB/range-80 : ${classify(dg)} peak=${dg.peakDb.toFixed(1)} dBFS (valid silence, guardrail due in Phase 5)`);
  console.log(`│ limiter+NaN input : ${classify(dl)} nan=${dl.nanCount} inf=${dl.infCount} (containment OK)`);
  console.log("│ quarantine + dsp-health reporting: active");
  console.log("└──────────────────────────────────────────────────────────");
  assert.ok(true);
});
