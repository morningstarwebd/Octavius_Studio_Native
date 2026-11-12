/**
 * tests/audio-gain-channels.test.ts
 * ─────────────────────────────────────────────────────────
 * Phase 2 — Gain / Amplify: independent L/R + Channel Link semantics
 * (reviewer A§2/A§3, frozen spec). The Web Audio topology assertions are
 * gone (native-execution cleanup); what survives is the def contract the
 * UI and the native rack both depend on:
 *
 *   Linked (ON):  yL = xL·G,  yR = xR·G          (single "Linked Gain" control)
 *   Unlinked (OFF): yL = xL·GL, yR = xR·GR       (independent Left/Right)
 *
 * Covers:
 *  1. Boolean param coercion (pvBool: "false"/0 must not read truthy —
 *     that kept the linked branch alive and silently disabled the L/R sliders).
 *  2. Control visibility contract: no dead sliders (Linked Gain hidden when
 *     unlinked; L/R hidden when linked).
 *  3. Automation bindings follow the mode (no lying automation).
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  defaultAudioParams,
  getAudioEffectDef,
  getAutomationBindings,
  pvBool,
} from "../src/features/editor/data/audio-effects";
import { bindingRequirementsMet } from "../src/features/editor/audio/automation/types";

const DEF = () => getAudioEffectDef("amplify-gain")!;

// ─── 2. Boolean coercion (pvBool is the surviving coercion contract) ───

test('pvBool: "false" (string) must select the UNLINKED branch semantics', () => {
  assert.equal(pvBool({ channelLink: "false" }, "channelLink", true), false);
  assert.equal(pvBool({ channelLink: 0 }, "channelLink", true), false);
  assert.equal(pvBool({ channelLink: "" }, "channelLink", true), false);
  assert.equal(pvBool({ channelLink: "true" }, "channelLink", false), true);
  assert.equal(pvBool({ channelLink: 1 }, "channelLink", false), true);
  assert.equal(pvBool({ channelLink: true }, "channelLink", false), true);
  assert.equal(pvBool({}, "channelLink", true), true); // absent → fallback
});

test("pvBool: absent param falls back, unlike JS truthiness", () => {
  assert.equal(pvBool({}, "missing", false), false);
  assert.equal(pvBool({ missing: null }, "missing", true), true);
  assert.equal(pvBool({ missing: undefined }, "missing", true), true);
});

// ─── 3. Control visibility contract (no dead sliders) ───────────────────

test("Linked Gain control is hidden when Channel Link is OFF; L/R hidden when ON", () => {
  const def = DEF();
  const gainCtl = def.controls.find((c) => c.key === "gainDb")!;
  const leftCtl = def.controls.find((c) => c.key === "leftGainDb")!;
  const rightCtl = def.controls.find((c) => c.key === "rightGainDb")!;

  assert.equal(bindingRequirementsMet(gainCtl.requires, { channelLink: true }), true);
  assert.equal(bindingRequirementsMet(gainCtl.requires, { channelLink: false }), false, "dead slider must hide when unlinked");
  assert.equal(bindingRequirementsMet(leftCtl.requires, { channelLink: true }), false);
  assert.equal(bindingRequirementsMet(leftCtl.requires, { channelLink: false }), true);
  assert.equal(bindingRequirementsMet(rightCtl.requires, { channelLink: false }), true);
});

// ─── 4. Automation bindings follow the mode (no lying automation) ───────

test("automation bindings gate on channelLink exactly like the topology", () => {
  const gainBindings = getAutomationBindings("amplify-gain", "gainDb");
  assert.ok(gainBindings.every((b) => b.requires?.channelLink === true));
  const leftBindings = getAutomationBindings("amplify-gain", "leftGainDb");
  assert.ok(leftBindings.every((b) => b.requires?.channelLink === false));
  const rightBindings = getAutomationBindings("amplify-gain", "rightGainDb");
  assert.ok(rightBindings.every((b) => b.requires?.channelLink === false));
});

test("default params cover every control key", () => {
  const def = DEF();
  const params = defaultAudioParams(def);
  for (const ctrl of def.controls) {
    assert.ok(
      Object.prototype.hasOwnProperty.call(params, ctrl.key),
      `defaultAudioParams missing ${ctrl.key}`
    );
  }
});
