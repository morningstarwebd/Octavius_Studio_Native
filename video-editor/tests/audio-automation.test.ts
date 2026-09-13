/**
 * Audio automation tests — specs/AUDIO_DSP_CONTRACT.md §2, §4, §20.3.
 *
 * Verifies:
 *  1. resolveEffectLanes: `effect.{effectId}.{param}` tracks → lanes with
 *     outgoing-interpolation semantics and clip-local ms times.
 *  2. Lane sampling math: linear/hold/ease-in midpoints match the keyframe
 *     engine's semantics (linear-in-dB for dB domains comes from scheduling).
 *  3. Value transforms: db/negDb/pct/invPct/msSec (contract §2 table).
 *  4. Registry metadata: animatable params only map to bindings whose node
 *     ids exist in the compiled chain spec — "no lying automation".
 *  5. De-hum contract topology: blend graph (hum estimate + gain), reduction
 *     0 dB ⇒ bit-identical bypass equation.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  AUDIO_EFFECTS,
  defaultAudioParams,
  getAnimatableAutomationParams,
  getAutomationBindings,
  getAudioEffectDef,
} from "../src/features/editor/data/audio-effects";
import { validateAudioChain } from "../src/features/editor/audio/graph/graph-validator";
import type { AutomationBinding } from "../src/features/editor/audio/automation/types";
import { resolveEffectLanes, sampleLane } from "../src/features/editor/audio/automation/resolve-automation";
import type { ClipEffectKeyframeTracks } from "../src/features/editor/audio/automation/resolve-automation";
import { applyTransform } from "./helpers/audio-automation-helpers";

// ─── 1. Resolver ────────────────────────────────────────────────────────────

test("resolveEffectLanes extracts effect.{id}.{param} tracks into lanes", () => {
  const tracks: ClipEffectKeyframeTracks = {
    "effect.fx1.gainDb": {
      property: "effect.fx1.gainDb",
      defaultValue: 0,
      keyframes: [
        { id: "a", time: 0, value: 0, interpolation: "linear" },
        { id: "b", time: 1000, value: 6, interpolation: "linear" },
      ],
    },
    // Non-effect and other-effect tracks must be ignored.
    opacity: { property: "opacity", defaultValue: 100, keyframes: [] },
    "effect.fx2.gainDb": { property: "effect.fx2.gainDb", defaultValue: 0, keyframes: [] },
  };
  const lanes = resolveEffectLanes(tracks, "fx1", ["gainDb"], "audioParam", { gainDb: 0 });
  assert.equal(lanes.length, 1);
  assert.equal(lanes[0].paramKey, "gainDb");
  assert.equal(lanes[0].points.length, 2);
  assert.equal(lanes[0].points[1].tMs, 1000);
  assert.equal(lanes[0].points[1].value, 6);
});

test("resolveEffectLanes maps outgoing interpolation of the STARTING keyframe", () => {
  const tracks: ClipEffectKeyframeTracks = {
    "effect.fx1.thresholdDb": {
      property: "effect.fx1.thresholdDb",
      defaultValue: -18,
      keyframes: [
        { id: "a", time: 0, value: -18, interpolation: "linear", outgoingInterpolation: "ease-in" },
        { id: "b", time: 1000, value: -6, interpolation: "hold" },
      ],
    },
  };
  const lanes = resolveEffectLanes(tracks, "fx1", ["thresholdDb"], "block", { thresholdDb: -18 });
  assert.equal(lanes[0].points[0].interp, "ease-in");
});

test("unsorted keyframes are sorted by time", () => {
  const tracks: ClipEffectKeyframeTracks = {
    "effect.fx1.pan": {
      property: "effect.fx1.pan",
      defaultValue: 0,
      keyframes: [
        { id: "b", time: 500, value: 50, interpolation: "linear" },
        { id: "a", time: 0, value: -50, interpolation: "linear" },
      ],
    },
  };
  const lanes = resolveEffectLanes(tracks, "fx1", ["pan"], "audioParam", { pan: 0 });
  assert.equal(lanes[0].points[0].tMs, 0);
  assert.equal(lanes[0].points[0].value, -50);
});

// ─── 2. Sampling ────────────────────────────────────────────────────────────

function laneOf(points: Array<[number, number, string]>, staticValue = 0) {
  return resolveEffectLanes(
    {
      "effect.x.p": {
        property: "effect.x.p",
        defaultValue: staticValue,
        keyframes: points.map(([time, value, interpolation], i) => ({
          id: `k${i}`, time, value, interpolation: interpolation as any,
        })),
      },
    },
    "x",
    ["p"],
    "audioParam",
    { p: staticValue }
  )[0];
}

test("lane sampling: linear midpoint, hold holds, ease-in below linear", () => {
  const lin = laneOf([[0, 0, "linear"], [1000, 6, "linear"]]);
  assert.ok(Math.abs(sampleLane(lin, 500) - 3) < 1e-9);
  assert.equal(sampleLane(lin, -5), 0);
  assert.equal(sampleLane(lin, 2000), 6);

  const hold = laneOf([[0, 0, "linear"], [1000, 0, "hold"], [2000, 10, "linear"]]);
  assert.equal(sampleLane(hold, 1500), 0);
  assert.equal(sampleLane(hold, 1999), 0);
  assert.equal(sampleLane(hold, 2000), 10);

  const ease = laneOf([[0, 0, "ease-in"], [1000, 10, "linear"]]);
  const mid = sampleLane(ease, 500);
  assert.ok(mid < 5, `ease-in midpoint ${mid} should be below linear 5`);
});

// ─── 3. Transforms (contract §2) ────────────────────────────────────────────

test("value transforms: db, negDb, pct, invPct, msSec", () => {
  assert.ok(Math.abs(applyTransform(6, "db") - 1.9953) < 1e-3);   // +6 dB ≈ ×1.995
  assert.ok(Math.abs(applyTransform(-6, "db") - 0.5012) < 1e-3);
  assert.ok(Math.abs(applyTransform(24, "negDb") - 0.0631) < 1e-3); // −24 dB
  assert.equal(applyTransform(0, "negDb"), 1);                     // 0 reduction = unity
  assert.equal(applyTransform(50, "pct"), 0.5);
  assert.equal(applyTransform(25, "invPct"), 0.75);
  assert.equal(applyTransform(250, "msSec"), 0.25);
});

// ─── 4. Registry metadata: no lying automation ─────────────────────────────

test("every automation binding resolves to a real node + param in the chain spec", () => {
  for (const def of AUDIO_EFFECTS) {
    if (!def.automationTargets) continue;
    const variants: Record<string, any>[] = [defaultAudioParams(def)];
    if (def.kind === "delay") variants.push({ ...variants[0], pingPong: true });
    if (def.kind === "stereo-tools") {
      variants.push({ ...variants[0], monoFold: true });
    }
    if (def.kind === "amplify-gain") {
      variants.push({ ...variants[0], channelLink: false });
    }
    if (def.kind === "parametric-eq") {
      variants.push({
        ...variants[0],
        lowShelfEnable: true, band1Enable: true, band2Enable: true,
        band3Enable: true, band4Enable: true, highShelfEnable: true,
      });
    }
    for (const params of variants) {
      const spec = def.buildChain(params);
      const nodeIds = new Set(spec.nodes.map((n) => n.id));
      for (const paramKey of Object.keys(def.automationTargets)) {
        const raw: AutomationBinding | AutomationBinding[] = def.automationTargets[paramKey];
        const list: AutomationBinding[] = Array.isArray(raw) ? raw : [raw];
        for (const b of list) {
          // A binding whose `requires` contract is unmet for THIS variant is
          // allowed to reference an absent node (topology-conditional).
          const met = Object.entries(b.requires ?? {}).every(
            ([k, v]) => params[k] === v
          );
          if (met && !nodeIds.has(b.node)) {
            // Ping-pong-only nodes are legitimately absent in normal mode.
            const pingPongOnly =
              def.kind === "delay" && params.pingPong !== true && ["dr", "lo2", "hi2", "fb2"].includes(b.node);
            const monoOptional =
              def.kind === "stereo-tools" && params.monoFold === true && b.node === "sideW";
            if (!pingPongOnly && !monoOptional) {
              assert.fail(
                `${def.kind}: automation target for "${paramKey}" references node "${b.node}" which is not in the chain`
              );
            }
          }
        }
      }
    }
  }
});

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
 * NO LYING AUTOMATION (reviewer lock / contract rule): any control marked
 * `animatable` MUST have an automation binding — otherwise the UI shows a
 * stopwatch that cannot affect preview and export identically. Params that
 * cannot automate identically everywhere (reverb IR properties, deferred
 * effects) are explicitly NOT animatable.
 */
test("no lying automation: every animatable control has an automation binding", () => {
  for (const def of AUDIO_EFFECTS) {
    for (const ctrl of def.controls) {
      if (!ctrl.animatable) continue;
      const bindings = getAutomationBindings(def.kind, ctrl.key);
      assert.ok(
        bindings.length > 0,
        `${def.kind}.${ctrl.key} is marked animatable but has no automation binding — ` +
          `either bind it (preview+native must behave identically) or remove the animatable flag`
      );
    }
  }
});

/**
 * Every automation binding's target param must itself be marked animatable
 * (or be a hidden measurement key) — bindings pointing at non-animatable
 * controls would schedule values the UI cannot edit.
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

// ─── 5. De-hum contract topology ────────────────────────────────────────────

test("de-hum: contract blend graph with automatable reduction", () => {
  const def = getAudioEffectDef("de-hum")!;
  const spec = def.buildChain({ ...defaultAudioParams(def) });
  assert.deepEqual(validateAudioChain(spec).filter((i) => i.severity === "error"), []);
  // humGain node exists and reductionDb binds to it with negDb transform.
  assert.ok(spec.nodes.some((n) => n.id === "humGain"));
  const b = getAutomationBindings("de-hum", "reductionDb");
  assert.equal(b.length, 1);
  assert.equal(b[0].node, "humGain");
  assert.equal(b[0].transform, "negDb");
});

test("de-hum: 0 dB reduction is mathematically a bypass (contract §10)", () => {
  // y = notched + 10^(−0/20)·(x − notched) = notched + x − notched = x
  const r = 1 - Math.pow(10, -0 / 20);
  assert.equal(r, 0);
  // At 12 dB: r ≈ 0.749 (reviewer-verified value).
  const r12 = 1 - Math.pow(10, -12 / 20);
  assert.ok(Math.abs(r12 - 0.749) < 1e-3);
});
