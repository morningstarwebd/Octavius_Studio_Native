/**
 * Audio automation registry metadata tests (def contract).
 *
 * The Web Audio runners are gone (2026-11-12 native-execution cleanup) —
 * lane resolution happens natively in Rust. What remains on the TS side is
 * the def METADATA (`automationTargets`) that the UI, the AI tools and the
 * keyframe tools read. These tests enforce that the metadata is honest:
 * every animatable control carries a binding, and every binding points at
 * an animatable control.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  AUDIO_EFFECTS,
  getAnimatableAutomationParams,
  getAutomationBindings,
} from "../src/features/editor/data/audio-effects";

test("getAnimatableAutomationParams: only bound, animatable params are automatable", () => {
  const gain = getAnimatableAutomationParams("amplify-gain");
  assert.deepEqual(gain, { gainDb: "audioParam", leftGainDb: "audioParam", rightGainDb: "audioParam" });
  // channelLink is a toggle (not animatable) and must NOT appear.
  assert.equal("channelLink" in gain, false);

  const limiter = getAnimatableAutomationParams("limiter");
  assert.equal(limiter.ceilingDb, "block");
  assert.equal(limiter.thresholdDb, "block");
  // lookaheadMs is static (latency-affecting) — never automatable.
  assert.equal("lookaheadMs" in limiter, false);

  // Normalize is a utility: not keyframeable at all.
  assert.deepEqual(getAnimatableAutomationParams("normalize"), {});
  assert.deepEqual(getAnimatableAutomationParams("loudness-normalize"), {});
});

test("getAutomationBindings: multi-bindings (compressor mix) flatten correctly", () => {
  const mix = getAutomationBindings("compressor", "mix");
  assert.equal(mix.length, 2);
  assert.ok(mix.some((b) => b.node === "wet" && b.transform === "pct"));
  assert.ok(mix.some((b) => b.node === "dryTap" && b.transform === "invPct"));
});

/**
 * Any control marked `animatable` MUST have an automation binding — otherwise
 * the UI shows a stopwatch on a parameter the engine cannot animate. The
 * native rack binds keyframes by `effect.<id>.<param>`, so an unbound
 * animatable control is dead UI.
 */
test("no lying automation: every animatable control has an automation binding", () => {
  for (const def of AUDIO_EFFECTS) {
    for (const ctrl of def.controls) {
      if (!ctrl.animatable) continue;
      const bindings = getAutomationBindings(def.kind, ctrl.key);
      assert.ok(
        bindings.length > 0,
        `${def.kind}.${ctrl.key} is marked animatable but has no automation binding — ` +
          `either bind it or remove the animatable flag`
      );
    }
  }
});

/**
 * Every automation binding's target param must itself be marked animatable —
 * bindings pointing at non-animatable controls would schedule values the UI
 * cannot edit.
 */
test("every automation binding corresponds to an animatable control", () => {
  for (const def of AUDIO_EFFECTS) {
    if (!def.automationTargets) continue;
    for (const paramKey of Object.keys(def.automationTargets)) {
      const ctrl = def.controls.find((c) => c.key === paramKey);
      assert.ok(
        ctrl?.animatable,
        `${def.kind}.${paramKey} has an automation binding but its control is not animatable`
      );
    }
  }
});
