/**
 * Audio effects registry + graph schema tests.
 *
 * Enforces the non-negotiable rules from data/audio-effects.ts:
 *   1. Every buildChain output passes validateAudioChain with zero ERRORS
 *      (would have caught the audited Phaser phantom-node bug).
 *   2. Every control key is consumed by its builder or is a documented
 *      runtime-measurement key — no lying sliders.
 *   3. Builders never mutate their params argument.
 *   4. Rack presets only combine production-status effects.
 *   5. Core math: gain conversion, normalize clamping, limiter latency.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import type { AppliedEffect } from "../src/features/editor/data/video-effects";

import {
  AUDIO_EFFECTS,
  AUDIO_RACK_PRESETS,
  defaultAudioParams,
  effectiveParamRules,
  getAudioEffectDef,
  isAudioEffectLive,
  rackPresetAvailability,
  dbToGain,
  isAudioEffectKind,
} from "../src/features/editor/data/audio-effects";
import { buildEffectStyle, splitEffectsByExecution } from "../src/features/editor/utils/video-effects-utils";
import { validateAudioChain, validateNumericParams } from "../src/features/editor/audio/graph/graph-validator";
import {
  computeNormalizeGain,
  measurePeak,
} from "../src/features/editor/audio/measure/analyze";

// ─── Fake minimal params for every def ───────────────────────────────────────

function paramsForAllDefs(): Record<string, Record<string, any>> {
  const out: Record<string, Record<string, any>> = {};
  for (const def of AUDIO_EFFECTS) {
    out[def.kind] = { ...defaultAudioParams(def) };
    // Exercise the toggled variants of conditional-topology builders too.
    if (def.kind === "stereo-tools") {
      out[`${def.kind}__mono`] = { ...out[def.kind], monoFold: true };
      out[`${def.kind}__swap`] = { ...out[def.kind], swapChannels: true };
      out[`${def.kind}__all`] = { ...out[def.kind], monoFold: true, swapChannels: true, invertPhaseL: true, invertPhaseR: true };
      out[`${def.kind}__unlinked`] = { ...out[def.kind] };
    }
    if (def.kind === "delay") {
      out[`${def.kind}__pingpong`] = { ...out[def.kind], pingPong: true };
    }
  }
  return out;
}

// ─── Rule 1: every chain validates ───────────────────────────────────────────

test("every audio effect chain passes graph validation (default + variants)", () => {
  for (const [key, params] of Object.entries(paramsForAllDefs())) {
    const kind = key.split("__")[0];
    const def = getAudioEffectDef(kind)!;
    const spec = def.buildChain(params);
    const errors = validateAudioChain(spec).filter((i) => i.severity === "error");
    assert.deepEqual(
      errors,
      [],
      `${kind}${key.includes("__") ? ` (${key.split("__")[1]})` : ""}: ${errors.map((e) => e.message).join("; ")}`
    );
  }
});

// ─── Rule 2: no lying sliders (control keys must appear in builder output or
// be measurement inputs consumed by buildChain/__-prefixed internals) ────────

test("every control key influences its effect — except declared STUBS, which must stay transparent", () => {
  // Controls whose effect flows through a runtime measurement step rather than
  // the declarative chain itself are explicitly allow-listed here.
  const MEASUREMENT_DRIVEN = new Set([
    "__measuredPeakDb", "__measuredLufs",
    "normalizeChannelsTogether", // consumed by computeNormalizeGain in analyze.ts
  ]);
  // Stub effects: chain is intentionally a passthrough; their controls become
  // binding the moment status flips to production (this assertion will then
  // start failing if they regress).
  const stubs = AUDIO_EFFECTS.filter((d) => d.status === "stub");
  for (const s of stubs) {
    const spec = s.buildChain(defaultAudioParams(s));
    const issues = validateAudioChain(spec).filter((i) => i.severity === "error");
    assert.deepEqual(issues, [], `stub ${s.kind} must still build a valid chain`);
    for (const node of spec.nodes) {
      if (node.type === "gain") {
        assert.equal(node.params?.gain, 1, `stub ${s.kind} must be unity passthrough`);
      }
    }
  }

  for (const def of AUDIO_EFFECTS) {
    // Stubs are covered by the transparency check; analysis tools never enter
    // a chain, so their controls configure panels, not graphs. Clip
    // transforms (e.g. time-stretch) are applied at the clip level, not via
    // the chain — the chain system refuses to insert them, so their
    // controls are also verified elsewhere (audio/time-stretch/apply.ts).
    if (def.status === "stub" || def.status === "analysis" || def.clipTransform) continue;
    for (const ctrl of def.controls) {
      if (MEASUREMENT_DRIVEN.has(ctrl.key)) continue;

      // Build with default and with the control pushed to an extreme; chains
      // must differ somewhere (nodes, edges, or a param value).
      const baseParams = defaultAudioParams(def);
      const extremeParams = { ...baseParams };

      // Honor dependency contracts: unmet `requires` are satisfied first so
      // the control is in its ACTIVE state when varied.
      if ("requires" in ctrl && ctrl.requires) {
        Object.assign(extremeParams, ctrl.requires);
      }
      // Measurement-driven limits bind against an actual measured level, so
      // probe BOTH a quiet (boost clamp binds) and a loud (cut clamp binds)
      // measurement — a control passes if it matters in EITHER scenario.
      const baseProbes: Record<string, any>[] =
        def.kind === "normalize"
          ? [
              { ...baseParams, __measuredPeakDb: -6 },
              { ...baseParams, __measuredPeakDb: 6 },
            ]
          : [baseParams];

      let varied = false;
      if (ctrl.type === "range" && typeof ctrl.default === "number") {
        const lo = ctrl.min ?? ctrl.default - 10;
        const hi = ctrl.max ?? ctrl.default + 10;
        outer: for (const bp of baseProbes) {
          for (const extreme of [lo, hi]) {
            if (extreme === ctrl.default) continue;
            const probe = { ...extremeParams, [ctrl.key]: extreme };
            if (JSON.stringify(def.buildChain(bp)) !== JSON.stringify(def.buildChain(probe))) {
              varied = true;
              break outer;
            }
          }
        }
      } else if (ctrl.type === "toggle") {
        extremeParams[ctrl.key] = !ctrl.default;
      } else if (ctrl.type === "select" && ctrl.options?.length) {
        const alt = ctrl.options.find((o) => String(o.value) !== String(ctrl.default));
        if (!alt) continue; // single-option select can't lie
        extremeParams[ctrl.key] = alt.value;
      }
      if (ctrl.type !== "range") {
        assert.ok(
          JSON.stringify(def.buildChain(baseParams)) !== JSON.stringify(def.buildChain(extremeParams)),
          `${def.kind}.${ctrl.key}: control has NO effect on the built chain`
        );
      } else {
        assert.ok(varied, `${def.kind}.${ctrl.key}: control has NO effect on the built chain`);
      }
    }
  }
});

// ─── Rule 3: purity ──────────────────────────────────────────────────────────

test("buildChain never mutates its params argument", () => {
  for (const def of AUDIO_EFFECTS) {
    const params = defaultAudioParams(def);
    const snapshot = JSON.stringify(params);
    def.buildChain(params as Record<string, any>);
    def.buildChain({ ...params, hpfEnable: true, band1Enable: true });
    assert.equal(JSON.stringify(params), snapshot, `${def.kind} mutated params`);
  }
});

// ─── Rule 4: preset honesty ──────────────────────────────────────────────────

test("production rack presets contain only production-status effects", () => {
  for (const preset of AUDIO_RACK_PRESETS) {
    const availability = rackPresetAvailability(preset);
    // After the production-readiness pass, every effect referenced by a
    // rack preset is production-status, so every preset is available.
    assert.deepEqual(availability.missing, [], `preset ${preset.id}: ${JSON.stringify(availability.missing)}`);
  }
});

// ─── Status gating ───────────────────────────────────────────────────────────

test("isAudioEffectLive gates on production status only", () => {
  assert.equal(isAudioEffectLive("amplify-gain"), true);
  assert.equal(isAudioEffectLive("limiter"), true);
  assert.equal(isAudioEffectLive("noise-reduction"), true);
  assert.equal(isAudioEffectLive("pitch-shift"), true);
  assert.equal(isAudioEffectLive("loudness-normalize"), true); // production (post-certification)
  assert.equal(isAudioEffectLive("nonexistent"), false);
});

// ─── Math ────────────────────────────────────────────────────────────────────

test("dbToGain conversions", () => {
  assert.ok(Math.abs(dbToGain(0) - 1) < 1e-12);
  assert.ok(Math.abs(dbToGain(6) - 1.9953) < 1e-3);
  assert.ok(Math.abs(dbToGain(-6) - 0.5012) < 1e-3);
});

test("computeNormalizeGain clamps both directions and honors channel policy", () => {
  const mkBufferish = (peaks: number[]) => ({
    channelPeaks: peaks,
    peak: Math.max(...peaks),
    peakDb: 20 * Math.log10(Math.max(...peaks)),
  });

  // −6.02 dBFS (peak 0.5) → target −1 ⇒ ≈+5 dB
  const linked = computeNormalizeGain(mkBufferish([0.5, 0.25]), {
    targetPeakDb: -1, maxBoostDb: 24, normalizeChannelsTogether: true,
  });
  assert.ok(Math.abs(linked.gainDb - (-1 - 20 * Math.log10(0.5))) < 0.01);

  // Boost cap respected.
  const capped = computeNormalizeGain(mkBufferish([0.001]), {
    targetPeakDb: -1, maxBoostDb: 6, normalizeChannelsTogether: true,
  });
  assert.equal(capped.gainDb, 6);

  // Cut limit respected (previously unbounded negative gain).
  const cut = computeNormalizeGain(mkBufferish([1.0]), {
    targetPeakDb: -24, maxBoostDb: 24, maxCutDb: 10, normalizeChannelsTogether: true,
  });
  assert.ok(Math.abs(cut.gainDb + 10) < 0.01, `expected −10 clamp, got ${cut.gainDb}`);

  // Unlinked uses the louder channel (conservative).
  const unlinked = computeNormalizeGain(
    { channelPeaks: [0.5, 0.05], peak: 0.5, peakDb: 20 * Math.log10(0.5) },
    { targetPeakDb: -1, maxBoostDb: 24, normalizeChannelsTogether: false }
  );
  assert.ok(Math.abs(unlinked.gainDb - 5.0206) < 0.05);
  assert.equal(unlinked.usedChannelPeak, "louder");
});

test("limiter reports lookahead latency", () => {
  const def = getAudioEffectDef("limiter")!;
  assert.ok(def.latencySamples);
  assert.equal(def.latencySamples!({}, 48000), 240); // 5 ms @ 48 kHz
});

test("reverb and delay report tails past clip end", () => {
  const reverb = getAudioEffectDef("reverb")!;
  assert.ok(reverb.tailSeconds!({ preDelayMs: 20, decaySec: 2 }) > 2);
  const delay = getAudioEffectDef("delay")!;
  const tail = delay.tailSeconds!({ timeMs: 250, feedbackPct: 50 });
  assert.ok(tail > 250 / 1000 && tail <= 8);
});

// ─── Validator regressions (the audit bugs) ──────────────────────────────────

test("validator catches phantom edge nodes (audited Phaser bug)", () => {
  const broken = {
    nodes: [{ id: "ap1", type: "biquad" as const }],
    edges: [{ from: "input", to: "ap1" }], // "input" doesn't exist
    input: "ap1",
    output: "ap1",
  };
  const issues = validateAudioChain(broken);
  assert.ok(issues.some((i) => i.severity === "error" && i.message.includes('"input"')));
});

test("validator catches cycles without a delay/worklet element", () => {
  const badCycle = {
    nodes: [
      { id: "a", type: "gain" as const },
      { id: "b", type: "gain" as const },
    ],
    edges: [
      { from: "a", to: "b" },
      { from: "b", to: "a" },
    ],
    input: "a",
    output: "b",
  };
  const issues = validateAudioChain(badCycle);
  assert.ok(issues.some((i) => i.severity === "error" && i.message.toLowerCase().includes("cycle")));

  // Same topology with a delay inside the loop is fine (delay/echo/chorus do this).
  const goodCycle = {
    nodes: [
      { id: "a", type: "gain" as const },
      { id: "d", type: "delay" as const },
    ],
    edges: [
      { from: "a", to: "d" },
      { from: "d", to: "a" },
    ],
    input: "a",
    output: "d",
  };
  const ok = validateAudioChain(goodCycle).filter((i) => i.severity === "error");
  assert.deepEqual(ok, []);
});

test("Nyquist-aware param validation flags out-of-range frequencies", () => {
  const errors = validateNumericParams(
    { hpfFreq: 30000 },
    [{ key: "hpfFreq", belowNyquist: true, positive: true }],
    { sampleRate: 44100 }
  );
  assert.ok(errors.some((e) => e.includes("Nyquist")));
  assert.deepEqual(
    validateNumericParams({ hpfFreq: 80 }, [{ key: "hpfFreq", belowNyquist: true, positive: true }], { sampleRate: 48000 }),
    []
  );
});

test("effectiveParamRules auto-derive Hz rules from controls", () => {
  const eq = getAudioEffectDef("parametric-eq")!;
  const rules = effectiveParamRules(eq);
  assert.ok(rules.some((r) => r.key === "hpfFreq" && r.belowNyquist));
});

// ─── Peak measurement ────────────────────────────────────────────────────────

test("measurePeak computes per-channel peaks and dBFS", async () => {
  // Minimal AudioBuffer stand-in (node has no Web Audio).
  const mkBuffer = (channels: number[][]) =>
    ({
      numberOfChannels: channels.length,
      length: channels[0].length,
      sampleRate: 48000,
      getChannelData: (ch: number) => Float32Array.from(channels[ch]),
    }) as unknown as AudioBuffer;

  const m = measurePeak(mkBuffer([[0.25, -0.5], [0.1, 0.05]]));
  assert.equal(m.channelPeaks[0], 0.5);
  assert.ok(Math.abs(m.channelPeaks[1] - 0.1) < 1e-6); // f32 rounding
  assert.ok(Math.abs(m.peak - 0.5) < 1e-6);
});

// ─── Audio-only isolation: audio effects must never touch the video pipeline ──

test("audio effects are never routed to the GPU/CSS visual split", () => {
  const audioOnly = splitEffectsByExecution(
    AUDIO_EFFECTS.filter((d) => d.status === "production").map((d) => ({
      id: d.kind,
      kind: d.kind,
      params: defaultAudioParams(d),
      enabled: true,
    }))
  );
  assert.equal(audioOnly.gpu.length, 0);
  assert.equal(audioOnly.css.length, 0);
});

test("audio effects do not alter buildEffectStyle output for video", () => {
  const videoApplied: AppliedEffect[] = [
    { id: "v", kind: "gaussian-blur", params: { blur: 2 }, enabled: true },
  ];
  const withAudio: AppliedEffect[] = [
    ...videoApplied,
    { id: "a", kind: "compressor", params: defaultAudioParams(getAudioEffectDef("compressor")!), enabled: true },
  ];

  const a = buildEffectStyle(videoApplied);
  const b = buildEffectStyle(withAudio);
  // Audio effects contribute nothing to the visual style string.
  assert.equal(b.filter, a.filter);
  assert.equal(JSON.stringify(b.style), JSON.stringify(a.style));

  // And the audio kind is explicitly excluded, not silently passed through.
  assert.ok(isAudioEffectKind("compressor"));
  const split = splitEffectsByExecution(withAudio);
  assert.ok(!split.gpu.some((e) => e.kind === "compressor"));
  assert.ok(!split.css.some((e) => e.kind === "compressor"));
  assert.ok(split.gpu.length + split.css.length >= 1);
});
