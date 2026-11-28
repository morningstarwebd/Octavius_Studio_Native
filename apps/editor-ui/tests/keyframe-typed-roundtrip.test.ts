/**
 * D-003 typed keyframe value round trip (editor → canonical snapshot → JSON).
 *
 * The Rust side is covered by `typed_keyframe_tests.rs`; this file pins the
 * TypeScript writer and the exact `{ type, data }` wire shape the Rust reader
 * and connector mirror consume.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { canonicalizeClipKeyframes } from "../src/features/editor/render/export/snapshot-canonicalize";
import type { KeyframeTrack, Keyframe } from "../src/features/editor/engine/engine-core";
import type { ExportClip, ExportKeyframe, ExportTypedKeyValue } from "../src/features/editor/render/export/types";

function makeClip(): ExportClip {
  return {
    id: "clip-1",
    type: "video",
    trackId: "track-1",
    name: "Clip",
    display: { from: 0, to: 5000 },
    trim: { from: 0, to: 5000 },
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0,
      opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: {},
    appliedEffects: [],
    keyframeIds: [],
  };
}

function kf(id: string, time: number, value: unknown): Keyframe {
  return { id, time, value, interpolation: "linear" } as Keyframe;
}

function roundTrip(k: ExportKeyframe): ExportKeyframe {
  return JSON.parse(JSON.stringify(k)) as ExportKeyframe;
}

test("scalar keyframes get a numeric typed payload and keep their scalar projection", () => {
  const track: KeyframeTrack = {
    property: "opacity",
    keyframes: [kf("n1", 0, 25)],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { opacity: track }, makeClip());
  const k = roundTrip(out.opacity.keyframes[0]);
  assert.equal(k.value, 0.25);
  assert.deepEqual(k.typedValue, { type: "number", data: 0.25 } satisfies ExportTypedKeyValue);
});

test("boolean keyframes preserve the real boolean, never a 0/1 substitute", () => {
  const track: KeyframeTrack = {
    property: "effect.adjust-extract_1.invert",
    keyframes: [kf("b1", 0, false), kf("b2", 1000, true)],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { [track.property]: track }, makeClip());
  const keys = out[track.property].keyframes.map(roundTrip);
  assert.deepEqual(keys.map((k) => k.value), [false, true]);
  assert.deepEqual(keys.map((k) => k.typedValue), [
    { type: "bool", data: false },
    { type: "bool", data: true },
  ]);
});

test("color keyframes keep a structured RGBA payload and their hex projection", () => {
  const track: KeyframeTrack = {
    property: "effect.tint.color",
    valueTypeName: "color",
    keyframes: [kf("c1", 0, "#336699")],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { [track.property]: track }, makeClip());
  const k = roundTrip(out[track.property].keyframes[0]);
  assert.equal(k.value, "#336699");
  assert.deepEqual(k.typedValue, {
    type: "color",
    data: [0.2, 0.4, 0.6, 1],
  } satisfies ExportTypedKeyValue);
});

test("unsupported shapes become an unknown payload holding the original value", () => {
  const opaque = { chunks: [1, 2, 3] };
  const track: KeyframeTrack = {
    property: "effect.future.opaque",
    keyframes: [kf("u1", 0, opaque)],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { [track.property]: track }, makeClip());
  const k = roundTrip(out[track.property].keyframes[0]);
  assert.deepEqual(k.typedValue, { type: "unknown", data: opaque });
});
