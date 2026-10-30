/**
 * tests/effect-nested-lumetri-path.test.ts
 *
 * The canonical track name of an effect parameter is
 * `effect.{effectId}.{paramPath}` and `paramPath` may be DOTTED
 * (`basicCorrection.whiteBalance.temperature`).
 *
 * What is proven here:
 *   1. the property registry keeps the dotted path intact (and parses it
 *      back);
 *   2. the panel write path and the Rust command write the NESTED branch —
 *      never a literal dotted key that would shadow the nested object;
 *   3. the browser preview merge writes the nested value too (a shallow
 *      spread used to let the nested object win over the animated value);
 *   4. a keyframe evaluated at the CLIP-LOCAL time (the clip's
 *      `display.from` offset included) resolves the nested value, and the
 *      half-frame epsilon still finds the keyframe at the playhead;
 *   5. undo / redo restores BOTH the parameter and its keyframe track.
 *
 * The native half of the round trip (the Rust evaluator resolving the same
 * dotted path against the nested params) is pinned by the Rust unit test in
 * `rust/export/crates/evaluation/src/effect_eval.rs`; the source contract
 * below keeps the two halves honest about the same path semantics.
 *
 * RUN: node --import tsx --test tests/effect-nested-lumetri-path.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import {
  makeEffectPropertyId,
  parseEffectPropertyId,
  getEffectParamValue,
  setEffectParamValue,
  isNestedEffectParamPath,
} from "../src/features/editor/engine/property-registry";
import { engineStore } from "../src/features/editor/engine/engine-core";
import {
  addClip,
  applyEffect,
  setKeyframeTrack,
  setPlayhead,
  updateEffectParams,
  updateLumetriPath,
} from "../src/features/editor/engine/commands";
import { getClipLocalTimeMs } from "../src/features/editor/engine/clip-time";
import { mergeEffectParams } from "../src/features/editor/player/effect-param-override-context";
import { sampleKeyValue, type KeyframeTrack } from "../src/features/editor/engine/keyframe-engine";

const PARAM_PATH = "basicCorrection.whiteBalance.temperature";

function makeClip(id: string, trackId: string, from: number, to: number) {
  return {
    id,
    type: "video" as const,
    trackId,
    name: "Clip",
    display: { from, to },
    trim: { from, to },
    transform: {
      x: 0,
      y: 0,
      scaleX: 1,
      scaleY: 1,
      rotate: 0,
      opacity: 1,
      flipX: false,
      flipY: false,
      anchorX: 0.5,
      anchorY: 0.5,
    },
    details: {},
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  };
}

/** A clip with one Lumetri effect whose white balance is NESTED. */
function seedClip(label: string, from = 1000, to = 3000) {
  const trackId = Object.keys(engineStore.getState().tracks)[0];
  assert.ok(trackId, "the empty project has a track");
  const clipId = `clip-lumetri-${label}`;
  const effectId = `fx-lumetri-${label}`;
  engineStore.dispatch(addClip(makeClip(clipId, trackId, from, to) as never, trackId));
  engineStore.dispatch(
    applyEffect(
      clipId,
      "lumetri-color",
      {
        basicCorrection: {
          whiteBalance: { temperature: 0, tint: 7 },
        },
      },
      effectId,
    ),
  );
  return { clipId, effectId };
}

function effectParams(clipId: string, effectId: string): Record<string, unknown> {
  const effect = engineStore
    .getState()
    .clips[clipId].appliedEffects.find((e) => e.id === effectId);
  return (effect?.params ?? {}) as Record<string, unknown>;
}

function whiteBalance(params: Record<string, unknown>): Record<string, unknown> {
  return (params.basicCorrection as Record<string, unknown>)
    .whiteBalance as Record<string, unknown>;
}

test("the canonical property id keeps the dotted param path intact", () => {
  const propertyId = makeEffectPropertyId("fx-lumetri-1", PARAM_PATH);
  assert.equal(propertyId, `effect.fx-lumetri-1.${PARAM_PATH}`);
  const parsed = parseEffectPropertyId(propertyId);
  assert.ok(parsed);
  assert.equal(parsed.effectId, "fx-lumetri-1");
  assert.equal(parsed.paramKey, PARAM_PATH, "the dotted path must survive the round trip");
  assert.ok(isNestedEffectParamPath(PARAM_PATH));
  assert.ok(!isNestedEffectParamPath("blur"));
});

test("the panel write path replaces the NESTED branch, not a literal key", () => {
  const before = {
    basicCorrection: { whiteBalance: { temperature: 0, tint: 7 } },
  };
  const after = setEffectParamValue(before, PARAM_PATH, 42);
  assert.equal(getEffectParamValue(after, PARAM_PATH), 42);
  assert.equal(
    getEffectParamValue(after, "basicCorrection.whiteBalance.tint"),
    7,
    "the sibling branch must survive",
  );
  assert.ok(
    !Object.prototype.hasOwnProperty.call(after, PARAM_PATH),
    "no literal dotted key may be written — it would shadow the nested object",
  );
  assert.equal(getEffectParamValue(before, PARAM_PATH), 0, "the source bag must not be mutated");
});

test("the Rust command writes the nested branch into the engine state", () => {
  const { clipId, effectId } = seedClip("cmd");
  engineStore.dispatch(updateLumetriPath(clipId, effectId, PARAM_PATH, 42));
  const params = effectParams(clipId, effectId);
  assert.equal(whiteBalance(params).temperature, 42, "the nested branch must hold the new value");
  assert.equal(whiteBalance(params).tint, 7, "the sibling must survive the deep merge");
  assert.ok(
    !Object.prototype.hasOwnProperty.call(params, PARAM_PATH),
    "the engine state must not carry a literal dotted key",
  );
});

test("the engine's effect update also writes the nested branch", () => {
  const { clipId, effectId } = seedClip("update");
  engineStore.dispatch(
    updateEffectParams(clipId, effectId, {
      basicCorrection: { whiteBalance: { temperature: 33 } },
    }),
  );
  const params = effectParams(clipId, effectId);
  assert.equal(whiteBalance(params).temperature, 33);
  assert.equal(whiteBalance(params).tint, 7);
});

test("the browser preview merge writes the nested value", () => {
  const overrides = new Map<string, Record<string, Record<string, unknown>>>();
  overrides.set("clip-preview", { "fx-preview": { [PARAM_PATH]: 55 } });
  const merged = mergeEffectParams(
    { current: overrides } as never,
    "clip-preview",
    "fx-preview",
    { basicCorrection: { whiteBalance: { temperature: 0, tint: 7 } } },
  );
  const wb = (merged.basicCorrection as Record<string, unknown>)
    .whiteBalance as Record<string, unknown>;
  assert.equal(
    wb.temperature,
    55,
    "the animated value must replace the nested branch (a shallow spread let the nested object win)",
  );
  assert.equal(wb.tint, 7, "the sibling must survive the merge");
  assert.ok(
    !Object.prototype.hasOwnProperty.call(merged, PARAM_PATH),
    "the merged params must not carry a literal dotted key",
  );
});

test("a keyframe resolves the nested value at the clip-local time", () => {
  const { clipId, effectId } = seedClip("kf");
  const propertyId = makeEffectPropertyId(effectId, PARAM_PATH);

  // The playhead is on the TIMELINE; the keyframe times are CLIP-LOCAL.
  engineStore.dispatch(setPlayhead(1500));
  assert.equal(
    getClipLocalTimeMs(clipId),
    500,
    "the clip's display.from offset must be subtracted",
  );

  const track: KeyframeTrack = {
    property: propertyId,
    defaultValue: 0,
    keyframes: [
      { id: "kf-0", time: 0, value: 0, interpolation: "linear" },
      { id: "kf-1", time: 500, value: 50, interpolation: "linear" },
      { id: "kf-2", time: 1000, value: 100, interpolation: "linear" },
    ],
  };
  engineStore.dispatch(setKeyframeTrack(clipId, propertyId, track));

  // Half a frame of tolerance, exactly like the panel's stopwatch.
  const fps = 30;
  const eps = Math.max(8, 1000 / Math.max(1, fps) / 2);
  const local = getClipLocalTimeMs(clipId);
  const hit = track.keyframes.find((k) => Math.abs(k.time - local) <= eps);
  assert.ok(hit, "the keyframe at the playhead must be found within half a frame");
  assert.equal(hit.time, 500);

  const value = sampleKeyValue(track, local);
  assert.equal(value, 50, "the ramp must resolve to its value at the clip-local time");

  // The half-frame epsilon: a playhead just inside half a frame still finds
  // the keyframe (the nudge stays strictly inside the epsilon so floating
  // point cannot flip the comparison).
  const halfFrame = 1000 / fps / 2;
  const nudge = halfFrame * 0.9;
  engineStore.dispatch(setPlayhead(1500 + nudge));
  const nudged = getClipLocalTimeMs(clipId);
  assert.ok(
    track.keyframes.find((k) => Math.abs(k.time - nudged) <= eps),
    "the keyframe must still be found half a frame away",
  );
  engineStore.dispatch(setPlayhead(1500));

  // And the resolved value reaches the preview as a NESTED value.
  const overrides = new Map<string, Record<string, Record<string, unknown>>>();
  overrides.set(clipId, { [effectId]: { [propertyId.split(".").slice(2).join(".")]: value } });
  const merged = mergeEffectParams(
    { current: overrides } as never,
    clipId,
    effectId,
    { basicCorrection: { whiteBalance: { temperature: 0, tint: 7 } } },
  );
  const wb = (merged.basicCorrection as Record<string, unknown>)
    .whiteBalance as Record<string, unknown>;
  assert.equal(wb.temperature, 50, "the animated value must reach the nested branch");
  assert.equal(wb.tint, 7);
});

test("undo and redo restore both the parameter and its keyframe track", () => {
  const { clipId, effectId } = seedClip("undo");
  const propertyId = makeEffectPropertyId(effectId, PARAM_PATH);
  engineStore.resetHistory();

  const track: KeyframeTrack = {
    property: propertyId,
    defaultValue: 0,
    keyframes: [{ id: "kf-1", time: 500, value: 42, interpolation: "linear" }],
  };

  // One gesture = one undo entry: the parameter write and the keyframe
  // write happen inside the same batch (that is what the panel does).
  engineStore.beginBatch();
  engineStore.dispatch(updateLumetriPath(clipId, effectId, PARAM_PATH, 42));
  engineStore.dispatch(setKeyframeTrack(clipId, propertyId, track));
  engineStore.endBatch("lumetri temperature");

  assert.equal(whiteBalance(effectParams(clipId, effectId)).temperature, 42);
  assert.ok(
    engineStore.getState().keyframesByClip[clipId]?.[propertyId],
    "the keyframe track exists",
  );

  // ONE undo restores BOTH halves.
  engineStore.undo();
  const afterUndo = effectParams(clipId, effectId);
  assert.equal(whiteBalance(afterUndo).temperature, 0, "the parameter is restored");
  assert.equal(whiteBalance(afterUndo).tint, 7);
  assert.equal(
    engineStore.getState().keyframesByClip[clipId]?.[propertyId],
    undefined,
    "the keyframe track is restored (removed)",
  );

  // And ONE redo brings both back.
  engineStore.redo();
  assert.equal(
    whiteBalance(effectParams(clipId, effectId)).temperature,
    42,
    "the parameter is redone",
  );
  assert.ok(
    engineStore.getState().keyframesByClip[clipId]?.[propertyId],
    "the keyframe track is redone",
  );

  engineStore.resetHistory();
});

test("the native evaluator resolves the same dotted path against the nested params", () => {
  // The Rust half of the round trip. The behaviour is proven by the Rust
  // unit test; this contract keeps the two halves on the same path
  // semantics (a dotted path is resolved against the NESTED params, never
  // against a flattened leaf name).
  const effectEvalDir = join(
    process.cwd(),
    "../../rust/export/crates/evaluation/src/effect_eval",
  );
  const params = readFileSync(join(effectEvalDir, "params.rs"), "utf8");
  const bridges = readFileSync(join(effectEvalDir, "bridges.rs"), "utf8");
  assert.match(params, /pub fn resolve_effect_param\(/, "the Rust resolver must exist");
  assert.match(
    bridges,
    /if !param_path\.contains\('\.'\)/,
    "the Rust evaluator must route dotted paths to the nested resolver",
  );
  assert.match(
    bridges,
    /resolve_effect_param\(nested_now, param_path\)/,
    "the dotted path must be resolved against the nested params",
  );
});
