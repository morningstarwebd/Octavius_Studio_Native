/**
 * tests/audio-gain-channels.test.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase 2 — Gain / Amplify: independent L/R + Channel Link semantics
 * (reviewer §2/§3, frozen spec):
 *
 *   Linked (ON):  yL = xL·G,  yR = xR·G          (single "Linked Gain" control)
 *   Unlinked (OFF): yL = xL·GL, yR = xR·GR       (independent Left/Right)
 *
 * Covers:
 *  1. buildChain topology per mode (linked = single gain; unlinked = upmix →
 *     splitter → per-channel gains → merger — the upmix makes L/R gains
 *     audible on MONO sources, the Phase 2 finding).
 *  2. Boolean param coercion ("false"/0 must not read truthy — that kept the
 *     linked branch alive and silently disabled the L/R sliders).
 *  3. Control visibility contract: no dead sliders (Linked Gain hidden when
 *     unlinked; L/R hidden when linked).
 *  4. Native rack parity: per-channel gains (Phase 2 Rust test mirrors this).
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  defaultAudioParams,
  getAudioEffectDef,
  getAutomationBindings,
} from "../src/features/editor/data/audio-effects";
import { validateAudioChain } from "../src/features/editor/audio/graph/graph-validator";
import { bindingRequirementsMet } from "../src/features/editor/audio/automation/types";

const DEF = () => getAudioEffectDef("amplify-gain")!;

function build(params: Record<string, unknown>) {
  const spec = DEF().buildChain!({ ...defaultAudioParams(DEF()), ...params });
  const issues = validateAudioChain(spec).filter((i) => i.severity === "error");
  assert.equal(issues.length, 0, `unlinked chain must validate: ${issues.map((i) => i.message).join("; ")}`);
  return spec;
}

// ─── 1. Topology per mode ───────────────────────────────────────────────────

test("linked mode compiles to a single shared gain stage", () => {
  const spec = build({ channelLink: true, gainDb: 3 });
  assert.deepEqual(spec.nodes.map((n) => n.id), ["gain"]);
  const g = spec.nodes[0].params!.gain as number;
  assert.ok(Math.abs(g - Math.pow(10, 3 / 20)) < 1e-9);
});

test("unlinked mode compiles to upmix → splitter → L/R gains → merger", () => {
  const spec = build({ channelLink: false, leftGainDb: 6, rightGainDb: -3 });
  assert.deepEqual(spec.nodes.map((n) => n.id), ["up", "split", "gl", "gr", "merge"]);
  const up = spec.nodes[0];
  assert.equal(up.params!.channelCount, 2, "explicit 2ch upmix");
  assert.equal(up.params!.channelCountMode, "explicit");
  assert.equal(up.params!.channelInterpretation, "speakers");
  const gl = spec.nodes.find((n) => n.id === "gl")!;
  const gr = spec.nodes.find((n) => n.id === "gr")!;
  assert.ok(Math.abs((gl.params!.gain as number) - Math.pow(10, 6 / 20)) < 1e-9);
  assert.ok(Math.abs((gr.params!.gain as number) - Math.pow(10, -3 / 20)) < 1e-9);
  // Channel-index routing: splitter 0 → gl, splitter 1 → gr, merger inputs 0/1.
  const edge = (from: string, to: string, fromChannel?: number, toChannel?: number) =>
    spec.edges.find((e) => e.from === from && e.to === to && e.fromChannel === fromChannel && e.toChannel === toChannel);
  assert.ok(edge("up", "split"));
  assert.ok(edge("split", "gl", 0));
  assert.ok(edge("split", "gr", 1));
  assert.ok(edge("gl", "merge", undefined, 0));
  assert.ok(edge("gr", "merge", undefined, 1));
  assert.equal(spec.input, "up");
  assert.equal(spec.output, "merge");
});

// ─── 2. Boolean coercion (root-cause candidate for "L/R doesn't work") ─────

test('channelLink: "false" (string) must select the UNLINKED branch, not stay truthy', () => {
  const spec = build({ channelLink: "false" as unknown as boolean });
  assert.ok(spec.nodes.some((n) => n.id === "gl"), "string 'false' must not keep the linked branch");
});

test("channelLink: 0 must select the UNLINKED branch", () => {
  const spec = build({ channelLink: 0 as unknown as boolean });
  assert.ok(spec.nodes.some((n) => n.id === "gl"));
});

// ─── 3. Control visibility contract (no dead sliders) ──────────────────────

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

// ─── 4. Automation bindings follow the mode (no lying automation) ──────────

test("automation bindings gate on channelLink exactly like the topology", () => {
  const gainBindings = getAutomationBindings("amplify-gain", "gainDb");
  assert.ok(gainBindings.every((b) => b.requires?.channelLink === true));
  const leftBindings = getAutomationBindings("amplify-gain", "leftGainDb");
  assert.ok(leftBindings.every((b) => b.requires?.channelLink === false));
  const rightBindings = getAutomationBindings("amplify-gain", "rightGainDb");
  assert.ok(rightBindings.every((b) => b.requires?.channelLink === false));
});
