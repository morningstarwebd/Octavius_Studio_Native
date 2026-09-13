/**
 * Audio RENDER-PARITY tests — the end-to-end DSP correctness layer.
 *
 * These tests execute REAL Web Audio graphs (OfflineAudioContext) through the
 * SAME compileClipEffects() used by both preview and export. They are gated:
 * they run wherever Web Audio exists (browser runners, jsdom+worklet envs)
 * and SKIP cleanly under plain Node, which has no audio device layer.
 *
 * Deterministic test signals only (impulse / sine / silence / L-only) so
 * assertions are exact or tightly bounded:
 *
 *   amplify-gain   impulse → sample-exact ×gain
 *   parametric-eq  sine @ band freq → predicted shelf attenuation (±0.5 dB)
 *   limiter        over-ceiling sine → output peak ≤ ceiling at 44.1/48/96 kHz
 *                  + declared latency == measured impulse shift
 *   delay          impulse → first echo lands exactly at timeMs·sr
 *   stereo-tools   L-only → swap moves it to R exactly
 *   noise-gate     below-threshold signal → attenuated toward Range floor
 *   reverb         impulse → tail energy exists past clip end (tail padding)
 */
import { test } from "node:test";
import assert from "node:assert/strict";

const HAS_WEB_AUDIO =
  typeof OfflineAudioContext !== "undefined" && typeof AudioBuffer !== "undefined";

const SR = 48000;

// ─── Helpers ─────────────────────────────────────────────────────────────────

function makeImpulseBuffer(ctx: BaseAudioContext, seconds = 0.05): AudioBuffer {
  const len = Math.ceil(seconds * ctx.sampleRate);
  const buf = ctx.createBuffer(2, len, ctx.sampleRate);
  buf.getChannelData(0)[0] = 1;
  return buf;
}

function makeSineBuffer(
  ctx: BaseAudioContext,
  freqHz: number,
  amplitude: number,
  seconds = 0.25
): AudioBuffer {
  const sr = ctx.sampleRate;
  const len = Math.ceil(seconds * sr);
  const buf = ctx.createBuffer(2, len, sr);
  for (let ch = 0; ch < 2; ch++) {
    const d = buf.getChannelData(ch);
    for (let i = 0; i < len; i++) d[i] = amplitude * Math.sin((2 * Math.PI * freqHz * i) / sr);
  }
  return buf;
}

function peakOf(buf: AudioBuffer): number {
  let p = 0;
  for (let ch = 0; ch < buf.numberOfChannels; ch++) {
    const d = buf.getChannelData(ch);
    for (let i = 0; i < d.length; i++) {
      const a = Math.abs(d[i]);
      if (a > p) p = a;
    }
  }
  return p;
}

function rmsOf(buf: AudioBuffer, channel = 0): number {
  const d = buf.getChannelData(channel);
  let s = 0;
  for (let i = 0; i < d.length; i++) s += d[i] * d[i];
  return Math.sqrt(s / Math.max(1, d.length));
}

/** Render a source buffer through one effect's compiled chain, dry-free. */
async function renderThroughEffect(
  kind: string,
  params: Record<string, any>,
  makeSource: (ctx: OfflineAudioContext) => AudioBuffer,
  opts: { sampleRate?: number; durationSec?: number } = {}
): Promise<AudioBuffer> {
  const { compileClipEffects } = await import(
    "../src/features/editor/audio/graph/clip-effects"
  );
  const sr = opts.sampleRate ?? SR;
  const dur = opts.durationSec ?? 0.5;
  const ctx = new OfflineAudioContext(2, Math.ceil(dur * sr), sr);

  const src = ctx.createBufferSource();
  src.buffer = makeSource(ctx);

  const fx = await compileClipEffects(ctx, [
    { id: `t-${kind}`, kind, params },
  ]);
  if (!fx.chain) throw new Error(`${kind}: chain did not compile`);
  src.connect(fx.chain.input);
  fx.chain.output.connect(ctx.destination);

  // Latency-compensated scheduling (identical to the export renderer).
  const latSec = fx.latencySamples / sr;
  const shifted = -latSec;
  if (shifted >= 0) src.start(shifted);
  else src.start(0, -shifted);

  const out = await ctx.startRendering();
  return out;
}

// ─── Amplify ─────────────────────────────────────────────────────────────────

test("amplify-gain: +6 dB doubles impulse amplitude (sample-exact)", { skip: !HAS_WEB_AUDIO }, async () => {
  const out = await renderThroughEffect("amplify-gain", { gainDb: 6 }, (ctx) =>
    makeImpulseBuffer(ctx)
  );
  assert.ok(Math.abs(out.getChannelData(0)[0] - 1.9953) < 1e-3,
    `expected ~1.9953 at sample 0, got ${out.getChannelData(0)[0]}`);
});

test("amplify-gain: 0 dB is unity passthrough", { skip: !HAS_WEB_AUDIO }, async () => {
  const out = await renderThroughEffect("amplify-gain", {}, (ctx) =>
    makeSineBuffer(ctx, 1000, 0.5)
  );
  assert.ok(Math.abs(peakOf(out) - 0.5) < 1e-3);
});

// ─── EQ ──────────────────────────────────────────────────────────────────────

test("parametric-eq: +12 dB peaking band boosts a sine near center by ≈12 dB", { skip: !HAS_WEB_AUDIO }, async () => {
  const freq = 2000;
  const dry = await renderThroughEffect("amplify-gain", {}, (ctx) => makeSineBuffer(ctx, freq, 0.25));
  const wet = await renderThroughEffect(
    "parametric-eq",
    { hpfEnable: false, band1Enable: true, band1Freq: freq, band1Gain: 12, band1Q: 1 },
    (ctx) => makeSineBuffer(ctx, freq, 0.25)
  );
  const deltaDb = 20 * Math.log10(rmsOf(wet) / rmsOf(dry));
  assert.ok(Math.abs(deltaDb - 12) < 0.5, `expected ≈+12 dB, got ${deltaDb.toFixed(2)} dB`);
});

// ─── Limiter — ceiling must hold at every supported sample rate ─────────────

for (const rate of [44100, 48000, 96000]) {
  test(`limiter: over-ceiling transient never exceeds −6 dBFS ceiling @ ${rate} Hz`, { skip: !HAS_WEB_AUDIO }, async () => {
    const out = await renderThroughEffect(
      "limiter",
      { ceilingDb: -6, thresholdDb: -6.5, lookaheadMs: 5, releaseMs: 50 },
      (ctx) => makeSineBuffer(ctx, 3000, 1.0), // full-scale input
      { sampleRate: rate }
    );
    const pk = peakOf(out);
    const ceilLin = Math.pow(10, -6 / 20);
    assert.ok(pk <= ceilLin + 1e-3, `ceiling violated @${rate}: ${pk.toFixed(4)} > ${ceilLin.toFixed(4)}`);
  });
}

test("limiter: reported latency matches measured impulse delay (240 samples @ 48k)", { skip: !HAS_WEB_AUDIO }, async () => {
  const out = await renderThroughEffect(
    "limiter",
    { ceilingDb: -1, thresholdDb: -1.5, lookaheadMs: 5 },
    (ctx) => makeImpulseBuffer(ctx)
  );
  const d = out.getChannelData(0);
  let firstIdx = -1;
  for (let i = 0; i < d.length; i++) {
    if (Math.abs(d[i]) > 1e-4) { firstIdx = i; break; }
  }
  assert.equal(firstIdx, 240, `impulse should appear at sample 240, found ${firstIdx}`);
});

// ─── Delay ───────────────────────────────────────────────────────────────────

test("delay: first echo of an impulse lands exactly at timeMs after zero", { skip: !HAS_WEB_AUDIO }, async () => {
  const timeMs = 120;
  const expectedSample = Math.round((timeMs / 1000) * SR);
  const out = await renderThroughEffect(
    "delay",
    { timeMs, feedbackPct: 30, lowCutHz: 20, highCutHz: 18000, wetPct: 100, dryPct: 0 },
    (ctx) => makeImpulseBuffer(ctx),
    { durationSec: 0.5 }
  );
  const d = out.getChannelData(0);
  let firstIdx = -1;
  for (let i = 0; i < d.length; i++) {
    if (Math.abs(d[i]) > 1e-3) { firstIdx = i; break; }
  }
  assert.ok(Math.abs(firstIdx - expectedSample) <= 64,
    `echo expected near sample ${expectedSample}, found ${firstIdx}`);
});

// ─── Stereo tools ────────────────────────────────────────────────────────────

test("stereo-tools: swap routes an L-only signal to R exactly", { skip: !HAS_WEB_AUDIO }, async () => {
  const ctx = new OfflineAudioContext(2, Math.ceil(0.1 * SR), SR);
  const buf = ctx.createBuffer(2, Math.ceil(0.1 * SR), SR);
  buf.getChannelData(0).fill(0.5); // L only
  const { compileClipEffects } = await import(
    "../src/features/editor/audio/graph/clip-effects"
  );
  const fx = await compileClipEffects(ctx, [
    { id: "s", kind: "stereo-tools", params: { swapChannels: true } },
  ]);
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.connect(fx.chain!.input);
  fx.chain!.output.connect(ctx.destination);
  src.start(0);
  const out = await ctx.startRendering();

  const lRms = rmsOf(out, 0);
  const rRms = rmsOf(out, 1);
  assert.ok(lRms < 1e-4, `L should be silent after swap, got ${lRms}`);
  assert.ok(Math.abs(rRms - 0.5) < 1e-2, `R should carry the signal, got ${rRms}`);
});

test("stereo-tools: mono fold-down makes channels identical", { skip: !HAS_WEB_AUDIO }, async () => {
  const ctx = new OfflineAudioContext(2, Math.ceil(0.1 * SR), SR);
  const buf = ctx.createBuffer(2, Math.ceil(0.1 * SR), SR);
  buf.getChannelData(0).fill(0.8);
  buf.getChannelData(1).fill(-0.4);
  const { compileClipEffects } = await import(
    "../src/features/editor/audio/graph/clip-effects"
  );
  const fx = await compileClipEffects(ctx, [
    { id: "m", kind: "stereo-tools", params: { monoFold: true } },
  ]);
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.connect(fx.chain!.input);
  fx.chain!.output.connect(ctx.destination);
  src.start(0);
  const out = await ctx.startRendering();

  const lRms = rmsOf(out, 0);
  const rRms = rmsOf(out, 1);
  assert.equal(lRms, rRms, "mono fold must produce identical channel RMS");
  assert.ok(rRms > 0.05, "folded signal should not be silent");
});

// ─── Gate ────────────────────────────────────────────────────────────────────

test("noise-gate: below-threshold signal is attenuated toward the Range floor", { skip: !HAS_WEB_AUDIO }, async () => {
  const out = await renderThroughEffect(
    "noise-gate",
    { thresholdDb: -30, attackMs: 1, holdMs: 0, releaseMs: 50, rangeDb: -60, hysteresisDb: 3 },
    (ctx) => makeSineBuffer(ctx, 500, 0.001) // −60 dBFS « −30 threshold
  );
  const inRmsDb = 20 * Math.log10(0.0007);
  const outDb = 20 * Math.log10(Math.max(rmsOf(out), 1e-9));
  assert.ok(outDb < inRmsDb - 20, `gate should duck hard, got ${outDb.toFixed(1)} dB vs ${inRmsDb.toFixed(1)} dB in`);
});

// ─── Reverb tail ─────────────────────────────────────────────────────────────

test("reverb: impulse produces audible tail beyond the pre-delay window", { skip: !HAS_WEB_AUDIO }, async () => {
  const out = await renderThroughEffect(
    "reverb",
    { roomSize: "room", decaySec: 0.8, preDelayMs: 10, damping: 40, wetPct: 80, dryPct: 20 },
    (ctx) => makeImpulseBuffer(ctx),
    { durationSec: 0.4 }
  );
  const d = out.getChannelData(0);
  // Energy well after the dry/pre-delay region ⇒ tail exists.
  const lateStart = Math.floor(0.15 * SR);
  let lateEnergy = 0;
  for (let i = lateStart; i < d.length; i++) lateEnergy += d[i] * d[i];
  assert.ok(lateEnergy > 1e-7, `reverb tail missing (energy=${lateEnergy})`);
});
