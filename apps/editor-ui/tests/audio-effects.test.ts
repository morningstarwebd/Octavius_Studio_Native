/**
 * Audio effects registry contract tests.
 *
 * Enforces the non-negotiable rules from data/audio-effects:
 *   1. Registry honesty: production rack presets contain only
 *      production-status effects.
 *   2. Status gating / chainability gating.
 *   3. Core def metadata math: gain conversion, latency/tail lookups.
 *   4. Param rules: Hz/Nyquist derivation + validation.
 *
 * The Web Audio graph is gone (2026-11-12 native-execution cleanup) — chain
 * builders/validators no longer exist; the native `ner-audio` rack is the
 * only DSP execution authority.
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
import { validateNumericParams } from "../src/features/editor/data/audio-effects/param-rules";
import { buildEffectStyle, splitEffectsByExecution } from "../src/features/editor/utils/video-effects-utils";

// ─── Rule 4: preset honesty ───────────────────────────────────────────

test("production rack presets contain only production-status effects", () => {
  for (const preset of AUDIO_RACK_PRESETS) {
    const availability = rackPresetAvailability(preset);
    assert.deepEqual(availability.missing, [], `preset ${preset.id}: ${JSON.stringify(availability.missing)}`);
  }
});

// ─── Status gating ─────────────────────────────────────────────────────

test("isAudioEffectLive gates on production status only", () => {
  assert.equal(isAudioEffectLive("amplify-gain"), true);
  assert.equal(isAudioEffectLive("limiter"), true);
  assert.equal(isAudioEffectLive("noise-reduction"), true);
  assert.equal(isAudioEffectLive("pitch-shift"), true);
  assert.equal(isAudioEffectLive("loudness-normalize"), true);
  assert.equal(isAudioEffectLive("nonexistent"), false);
});

test("every def has a unique kind and a non-empty control set", () => {
  const kinds = new Set<string>();
  for (const def of AUDIO_EFFECTS) {
    assert.ok(def.kind.length > 0, "def kind must be non-empty");
    assert.ok(!kinds.has(def.kind), `duplicate def kind ${def.kind}`);
    kinds.add(def.kind);
    assert.ok(def.controls.length > 0, `${def.kind}: def must declare controls (UI renders them)`);
    for (const ctrl of def.controls) {
      assert.ok(typeof ctrl.key === "string" && ctrl.key.length > 0, `${def.kind}: control key`);
      assert.ok(ctrl.label.length > 0, `${def.kind}.${ctrl.key}: control label`);
    }
  }
});

// ─── Math ──────────────────────────────────────────────────────────────

test("dbToGain conversions", () => {
  assert.ok(Math.abs(dbToGain(0) - 1) < 1e-12);
  assert.ok(Math.abs(dbToGain(6) - 1.9953) < 1e-3);
  assert.ok(Math.abs(dbToGain(-6) - 0.5012) < 1e-3);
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

// ─── Param rules (incl. moved validator regression tests) ───────────────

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

// ─── Audio-only isolation: audio effects must never touch the video pipeline ───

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
  assert.equal(b.filter, a.filter);
  assert.equal(JSON.stringify(b.style), JSON.stringify(a.style));

  assert.ok(isAudioEffectKind("compressor"));
  const split = splitEffectsByExecution(withAudio);
  assert.ok(!split.gpu.some((e) => e.kind === "compressor"));
  assert.ok(!split.css.some((e) => e.kind === "compressor"));
  assert.ok(split.gpu.length + split.css.length >= 1);
});
