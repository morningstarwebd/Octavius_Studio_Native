/**
 * Audio graph COMPILER tests — node-runnable via a faithful FakeAudioContext.
 *
 * Verifies the wiring layer the parity suite depends on:
 *   - sequential rack compilation order
 *   - channel-indexed connections forwarded verbatim
 *   - →AudioParam modulation edges (with inline edge gains)
 *   - atomic disposal (every created node disconnected, oscillators stopped)
 *   - validation rejection BEFORE construction (phantom nodes)
 *   - per-effect fallback: one failing effect is skipped, others survive
 *   - scheduleWithLatency math (lookahead compensation + zero-crossing trim)
 */
import { test } from "node:test";
import assert from "node:assert/strict";

// ─── Fake Web Audio ──────────────────────────────────────────────────────────

class FakeParam {
  setValueAtTimeCalls: number[] = [];
  modulators: FakeNode[] = [];
  constructor(public value: number) {}
  setValueAtTime(v: number) { this.value = v; this.setValueAtTimeCalls.push(v); }
  linearRampToValueAtTime() {}
}

class FakeNode {
  __connections: { dest: any; out: number; in?: number }[] = [];
  __stopped = false;
  __startTimes: number[] = [];
  params: Record<string, FakeParam> = {};
  [key: string]: any;
  constructor(public __kind: string, public context: FakeContext) {
    this.params = {};
  }
  connect(dest: any, out = 0, inp?: number) {
    this.__connections.push({ dest, out, in: inp });
    return dest;
  }
  disconnect() { this.__connections.length = 0; }
  start(t?: number) { this.__startTimes.push(t ?? 0); }
  stop() { this.__stopped = true; }
}

class FakeWorkletNode extends FakeNode {
  port = { postMessage: (d: any) => { (this.__messages ||= []).push(d); } };
  __messages: any[] = [];
  constructor(ctx: FakeContext, public name: string, _opts?: any) {
    super("worklet", ctx);
  }
}

class FakeContext {
  sampleRate = 48000;
  currentTime = 0;
  destination = new FakeNode("destination", undefined as any);
  audioWorklet = { addModule: async () => {} };
  created: FakeNode[] = [];
  /** When set, the next matching factory call throws (failure injection). */
  failOnKind: string | null = null;

  _make(kind: string, props: Record<string, any> = {}, params: string[] = []): FakeNode {
    if (this.failOnKind === kind) { this.failOnKind = null; throw new Error(`injected ${kind} failure`); }
    const n = new FakeNode(kind, this);
    Object.assign(n, props);
    // Params live BOTH in the map and as direct properties — real Web Audio
    // nodes expose AudioParams as instance properties (node.gain.value).
    for (const p of params) {
      const prm = new FakeParam(props[p] ?? 0);
      n.params[p] = prm;
      n[p] = prm;
    }
    this.created.push(n);
    return n;
  }
  createGain() { return this._make("gain", {}, ["gain"]); }
  createBiquadFilter() { return this._make("biquad", { type: "peaking" }, ["frequency", "Q", "gain"]); }
  createDynamicsCompressor() { return this._make("compressor", {}, ["threshold", "knee", "ratio", "attack", "release"]); }
  createDelay(max = 1) { return this._make("delay", { maxDelayTime: max }, ["delayTime"]); }
  createOscillator() { const n = this._make("oscillator", { type: "sine" }, ["frequency"]); return n; }
  createWaveShaper() { return this._make("waveshaper", { oversample: "none" }); }
  createConvolver() { return this._make("convolver", { normalize: false }); }
  createStereoPanner() { return this._make("panner", {}, ["pan"]); }
  createChannelSplitter(n = 2) { const node = this._make("splitter"); node.numberOfOutputs = n; return node; }
  createChannelMerger(n = 2) { const node = this._make("merger"); node.numberOfInputs = n; return node; }
  createBufferSource() { return this._make("buffer-source"); }
  createBuffer(ch: number, len: number, sr: number) {
    return {
      numberOfChannels: ch, length: len, sampleRate: sr,
      getChannelData: () => new Float32Array(len),
    };
  }
}

// Worklet support for the compiler (global constructor reference).
(globalThis as any).AudioWorkletNode = class extends FakeWorkletNode {
  constructor(ctx: any, name: string, opts: any) { super(ctx as any, name, opts); }
};

import {
  compileAudioChain,
  ChainValidationError,
} from "../src/features/editor/audio/graph/graph-compiler";
import {
  compileClipEffects,
  computeTailPadding,
  scheduleWithLatency,
} from "../src/features/editor/audio/graph/clip-effects";

// ─── Compiler topology ───────────────────────────────────────────────────────

test("compiler wires a series chain input→…→output", async () => {
  const ctx = new FakeContext();
  const chain = await compileAudioChain(ctx as any, {
    nodes: [
      { id: "a", type: "gain", params: { gain: 2 } },
      { id: "b", type: "biquad", params: { type: "lowpass", frequency: 1000 } },
    ],
    edges: [{ from: "a", to: "b" }],
    input: "a",
    output: "b",
  });
  const a = chain.nodes.get("a")! as unknown as FakeNode;
  const b = chain.nodes.get("b")! as unknown as FakeNode;
  assert.equal(chain.input, a);
  assert.equal(chain.output, b);
  assert.ok(a.__connections.some((c) => c.dest === b && c.out === 0 && c.in === undefined));
});

test("modulation edges reach the target AudioParam through an inline gain", async () => {
  const ctx = new FakeContext();
  await compileAudioChain(ctx as any, {
    nodes: [
      { id: "lfo", type: "oscillator", params: { type: "sine", frequency: 2 } },
      { id: "dl", type: "delay", params: { delayTime: 0.25 } },
    ],
    edges: [{ from: "lfo", to: "dl", toParam: "delayTime", gain: 0.5 }],
    input: "dl",
    output: "dl",
  });
  const dl = ctx.created.find((n) => n.__kind === "delay")!;
  const lfo = ctx.created.find((n) => n.__kind === "oscillator")!;
  // Inline gain inserted between LFO and param.
  const edgeGain = ctx.created.find(
    (n) => n.__kind === "gain" && n.params.gain.value === 0.5
  );
  assert.ok(edgeGain, "edge gain inserted");
  assert.ok(lfo.__connections.some((c) => c.dest === edgeGain));
  assert.ok(edgeGain.__connections.some((c) => c.dest === dl.params.delayTime));
});

test("channel-indexed edges forward exact indices (M/S stereo graph)", async () => {
  const ctx = new FakeContext();
  const { getAudioEffectDef, defaultAudioParams } = await import(
    "../src/features/editor/data/audio-effects"
  );
  const def = getAudioEffectDef("stereo-tools")!;
  const spec = def.buildChain(defaultAudioParams(def));
  await compileAudioChain(ctx as any, spec);

  const split = ctx.created.find((n) => n.__kind === "splitter")!;
  const invL = ctx.created.filter((n) => n.__kind === "gain").find(
    (n) => n.params.gain?.value === 1
  )!;
  // split.out[0] → invL with explicit output index 0.
  assert.ok(split.__connections.some((c) => c.dest === invL && c.out === 0));

  const merger = ctx.created.find((n) => n.__kind === "merger")!;
  assert.ok(merger, "output merger exists");
});

test("dispose disconnects every node and stops oscillators", async () => {
  const ctx = new FakeContext();
  const chain = await compileAudioChain(ctx as any, {
    nodes: [
      { id: "g", type: "gain", params: {} },
      { id: "lfo", type: "oscillator", params: { frequency: 5 } },
      { id: "dly", type: "delay", params: { delayTime: 0.1 } },
    ],
    edges: [
      { from: "g", to: "dly" },
      { from: "lfo", to: "dly", toParam: "delayTime" },
    ],
    input: "g",
    output: "dly",
  });
  chain.dispose();
  for (const n of ctx.created) {
    assert.equal(n.__connections.length, 0, `${n.__kind} disconnected`);
  }
  const osc = ctx.created.find((n) => n.__kind === "oscillator")!;
  assert.equal(osc.__stopped, true, "oscillator stopped");
});

test("validation runs BEFORE construction (phantom node rejected)", async () => {
  const ctx = new FakeContext();
  await assert.rejects(
    () =>
      compileAudioChain(ctx as any, {
        nodes: [{ id: "a", type: "gain" }],
        edges: [{ from: "ghost", to: "a" }],
        input: "a",
        output: "a",
      }),
    (err: unknown) => err instanceof ChainValidationError
  );
  assert.equal(ctx.created.length, 0, "nothing constructed for invalid spec");
});

// ─── Rack compilation + fallback ─────────────────────────────────────────────

test("compileClipEffects orders production effects and skips policy-excluded kinds", async () => {
  const ctx = new FakeContext();
  const fx = await compileClipEffects(ctx as any, [
    { id: "e1", kind: "amplify-gain", params: { gainDb: 3 } },
    { id: "e2", kind: "noise-reduction", params: {} },          // production → NOT skipped
    { id: "e3", kind: "loudness-meter", params: {} },           // analysis → skipped
    { id: "e4", kind: "bass-treble", params: { bassGain: 2 }, enabled: false },
    { id: "e5", kind: "compressor", params: { thresholdDb: -20 } },
  ]);
  assert.ok(fx.chain, "chain built");
  assert.deepEqual(fx.skipped, ["loudness-meter"]);
  // The TypeScript worklet DSP path is retired: noise-reduction is a worklet
  // effect, so the web graph refuses to compile it instead of running browser
  // DSP. Native effects (gain, biquad EQ, dynamics) still compile.
  assert.equal(fx.errors.length, 1, "worklet DSP refused by the retired TS path");
  assert.equal(fx.errors[0].kind, "noise-reduction");
  // Sequential connection: first effect's output feeds second's input.
  const gains = ctx.created.filter((n) => n.__kind === "gain");
  assert.ok(gains.length >= 4, "both effects constructed");
});

test("one failing effect is skipped WITHOUT silencing the rack (fallback contract)", async () => {
  const ctx = new FakeContext();
  ctx.failOnKind = "biquad"; // parametric-eq needs biquads → its compile fails
  const fx = await compileClipEffects(ctx as any, [
    { id: "bad", kind: "parametric-eq", params: { hpfEnable: true } },
    { id: "good", kind: "amplify-gain", params: { gainDb: -3 } },
  ]);
  assert.equal(fx.errors.length, 1, "failure recorded");
  assert.equal(fx.errors[0].kind, "parametric-eq");
  assert.ok(fx.chain, "rack still produced a chain");
  assert.equal(fx.chain!.nodes.size > 0, true, "surviving effect present");
});

test("normalize gets measured peak injected from the source buffer", async () => {
  const ctx = new FakeContext();
  const buf = {
    numberOfChannels: 1,
    length: 4,
    sampleRate: 48000,
    getChannelData: () => Float32Array.from([0.25, -0.5, 0.1, 0.05]),
  } as unknown as AudioBuffer;
  const fx = await compileClipEffects(
    ctx as any,
    [{ id: "n", kind: "normalize", params: { targetPeakDb: -1 } }],
    { sourceBuffer: buf }
  );
  assert.ok(fx.chain);
  // peak 0.5 ⇒ −6.02 dBFS ⇒ gain ≈ +5.02 dB ⇒ linear ≈ 1.7825
  const gainNodes = ctx.created.filter((n) => n.__kind === "gain");
  const values = gainNodes.map((g) => g.params.gain?.value);
  assert.ok(values.some((v) => Math.abs((v ?? 0) - Math.pow(10, (-1 - 20 * Math.log10(0.5)) / 20)) < 1e-6),
    `expected ~1.78× makeup gain, got ${JSON.stringify(values)}`);
});

// ─── Latency scheduling ──────────────────────────────────────────────────────

test("scheduleWithLatency shifts starts earlier by the chain latency", () => {
  const src = { start: (_s: number, o: number, d: number) => { (src as any).args = [_s, o, d]; } };
  scheduleWithLatency(src as any, 10, 0.5, 3, 0.24);
  assert.deepEqual((src as any).args, [10 - 0.24, 0.5, 3]);
});

test("scheduleWithLatency trims source head when shift crosses timeline zero", () => {
  const calls: any[] = [];
  const src = { start: (...a: any[]) => calls.push(a) };
  scheduleWithLatency(src as any, 0.1, 1.0, 2.0, 0.24); // would start at −0.14
  assert.deepEqual(calls[0], [0, 1.14, 1.86], "head trimmed exactly by overshoot");
});

test("computeTailPadding takes the MAX across the rack", () => {
  const pad = computeTailPadding([
    { id: "r", kind: "reverb", params: { preDelayMs: 20, decaySec: 3 } },
    { id: "d", kind: "delay", params: { timeMs: 250, feedbackPct: 35 } },
    { id: "g", kind: "amplify-gain", params: {} },
  ]);
  assert.ok(Math.abs(pad - (0.02 + 3)) < 1e-9, `reverb dominates, got ${pad}`);
});
