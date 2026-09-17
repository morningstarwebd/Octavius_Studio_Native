/**
 * Phase 1 canonicalization tests — snapshot-canonicalize.ts
 *
 * Verifies the snapshot writer canonicalization boundary:
 *   - keyframe renames (positionX→x, positionY→y, rotation→rotate)
 *   - scale expansion (scale → scaleX + scaleY, ÷100)
 *   - explicit scaleX/scaleY precedence over expanded scale
 *   - percent → fraction scaling (opacity/anchor/crop*)
 *   - adjustment keyframes → effect.{effectId}.{param}
 *   - unknown properties warn + passthrough (no silent drop)
 *   - crop canonicalization: percent → fraction, legacy crop{} → fractions
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  canonicalizeClipKeyframes,
  canonicalizeCropDetails,
} from "../src/features/editor/render/export/snapshot-canonicalize";
import type { KeyframeTrack } from "../src/features/editor/engine/engine-core";
import type { ExportClip } from "../src/features/editor/render/export/types";

// ─── Helpers ────────────────────────────────────────────────────────────────

function makeTrack(
  property: string,
  value: number,
  defaultValue = value,
  interpolation: KeyframeTrack["keyframes"][number]["interpolation"] = "linear",
): KeyframeTrack {
  return {
    property,
    keyframes: [{ id: `${property}-kf`, time: 0, value, interpolation }],
    defaultValue,
  };
}

function makeClip(overrides?: Partial<ExportClip>): ExportClip {
  return {
    id: "clip-1",
    type: "video",
    trackId: "track-1",
    name: "Clip",
    display: { from: 0, to: 5000 },
    trim: { from: 0, to: 5000 },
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
    keyframeIds: [],
    ...overrides,
  };
}

// ─── Keyframe canonicalization ──────────────────────────────────────────────

test("positionX/positionY/rotation rename to x/y/rotate with no value scaling", () => {
  const tracks = {
    positionX: makeTrack("positionX", 100),
    positionY: makeTrack("positionY", -50),
    rotation: makeTrack("rotation", 45),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks);

  assert.deepEqual(Object.keys(result).sort(), ["rotate", "x", "y"].sort());
  assert.equal(result.x.keyframes[0]?.value, 100);
  assert.equal(result.y.keyframes[0]?.value, -50);
  assert.equal(result.rotate.keyframes[0]?.value, 45);
});

test("scale expands to scaleX + scaleY with percent → factor conversion", () => {
  const tracks = {
    scale: makeTrack("scale", 150),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks);

  assert.equal(result.scaleX.keyframes[0]?.value, 1.5);
  assert.equal(result.scaleY.keyframes[0]?.value, 1.5);
  assert.equal(result.scaleX.defaultValue, 1.5);
});

test("explicit scaleX overrides expanded scale; scaleY keeps expanded value", () => {
  const tracks = {
    scale: makeTrack("scale", 150),
    scaleX: makeTrack("scaleX", 220),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks);

  assert.equal(result.scaleX.keyframes[0]?.value, 2.2, "explicit scaleX must win");
  assert.equal(result.scaleY.keyframes[0]?.value, 1.5, "scaleY keeps expanded value");
});

test("percent-unit canonical properties are converted to 0..1 factors", () => {
  const tracks = {
    opacity: makeTrack("opacity", 50),
    anchorX: makeTrack("anchorX", 25),
    anchorY: makeTrack("anchorY", 75),
    scaleX: makeTrack("scaleX", 80),
    scaleY: makeTrack("scaleY", 80),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks);

  assert.equal(result.opacity.keyframes[0]?.value, 0.5);
  assert.equal(result.anchorX.keyframes[0]?.value, 0.25);
  assert.equal(result.anchorY.keyframes[0]?.value, 0.75);
  assert.equal(result.scaleX.keyframes[0]?.value, 0.8);
  assert.equal(result.scaleY.keyframes[0]?.value, 0.8);
});

test("crop percent values are converted to fractions", () => {
  const tracks = {
    cropTop: makeTrack("cropTop", 10),
    cropRight: makeTrack("cropRight", 5),
    cropBottom: makeTrack("cropBottom", 15),
    cropLeft: makeTrack("cropLeft", 20),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks);

  assert.equal(result.cropTop.keyframes[0]?.value, 0.1);
  assert.equal(result.cropRight.keyframes[0]?.value, 0.05);
  assert.equal(result.cropBottom.keyframes[0]?.value, 0.15);
  assert.equal(result.cropLeft.keyframes[0]?.value, 0.2);
});

test("x/y/rotate canonical properties pass through unchanged", () => {
  const tracks = {
    x: makeTrack("x", 42),
    y: makeTrack("y", -7),
    rotate: makeTrack("rotate", 90),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks);

  assert.equal(result.x.keyframes[0]?.value, 42);
  assert.equal(result.y.keyframes[0]?.value, -7);
  assert.equal(result.rotate.keyframes[0]?.value, 90);
});

test("adjustment keyframes map to effect.{effectId}.{param} when effect exists", () => {
  const clip = makeClip({
    appliedEffects: [
      { id: "fx-blur-1", kind: "blur", params: { radius: 10 }, enabled: true },
      { id: "fx-sat-1", kind: "saturate", params: { saturation: 120 }, enabled: true },
    ],
  });

  const tracks = {
    blur: makeTrack("blur", 8),
    saturation: makeTrack("saturation", 130),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks, clip);

  assert.equal(result["effect.fx-blur-1.radius"].keyframes[0]?.value, 8);
  assert.equal(result["effect.fx-sat-1.saturation"].keyframes[0]?.value, 130);
});

test("adjustment keyframes with no matching effect warn and passthrough", () => {
  const clip = makeClip({ appliedEffects: [] });
  const tracks = {
    blur: makeTrack("blur", 8),
  };

  const originalWarn = console.warn;
  const warnings: string[] = [];
  console.warn = (msg: unknown) => warnings.push(String(msg));

  try {
    const result = canonicalizeClipKeyframes("clip-1", tracks, clip);

    // No synthesized effect — original track is preserved under its name.
    assert.equal(result.blur.keyframes[0]?.value, 8);
    assert.equal(result["effect.fx-blur-1.radius"], undefined);
    assert.equal(clip.appliedEffects.length, 0, "must not synthesize an effect");
    assert.ok(
      warnings.some((w) => w.includes("adjustment keyframe") && w.includes("blur")),
      "must warn when an adjustment keyframe has no matching effect",
    );
  } finally {
    console.warn = originalWarn;
  }
});

test("volume/timeRemap/playbackRate pass through unchanged (deferred to Phase 1A)", () => {
  const tracks = {
    volume: makeTrack("volume", 80),
    timeRemap: makeTrack("timeRemap", 100),
    playbackRate: makeTrack("playbackRate", 1),
  };

  const result = canonicalizeClipKeyframes("clip-1", tracks);

  assert.equal(result.volume.keyframes[0]?.value, 80);
  assert.equal(result.timeRemap.keyframes[0]?.value, 100);
  assert.equal(result.playbackRate.keyframes[0]?.value, 1);
});

test("unknown keyframe properties warn and passthrough (no silent drop)", () => {
  const tracks = {
    unknownProp: makeTrack("unknownProp", 5),
  };

  const originalWarn = console.warn;
  const warnings: string[] = [];
  console.warn = (msg: unknown) => warnings.push(String(msg));

  try {
    const result = canonicalizeClipKeyframes("clip-1", tracks);

    assert.equal(result.unknownProp.keyframes[0]?.value, 5);
    assert.ok(
      warnings.some((w) => w.includes("unknown keyframe property") && w.includes("unknownProp")),
      "must warn for unknown keyframe properties",
    );
  } finally {
    console.warn = originalWarn;
  }
});

// ─── Crop canonicalization ──────────────────────────────────────────────────

test("crop percent details convert to fractions", () => {
  const details: Record<string, unknown> = { cropLeft: 10, cropTop: 20, cropRight: 5, cropBottom: 15 };
  canonicalizeCropDetails(details, 1920, 1080);

  assert.equal(details.cropLeft, 0.1);
  assert.equal(details.cropTop, 0.2);
  assert.equal(details.cropRight, 0.05);
  assert.equal(details.cropBottom, 0.15);
});

test("legacy details.crop object converts to fractions using source dims", () => {
  // Media 1920×1080, visible box (100, 50, 900, 500):
  //   left = 100/1920 = 0.0521
  //   top = 50/1080 = 0.0463
  //   right = (1920 - (100+900))/1920 = 0.4792
  //   bottom = (1080 - (50+500))/1080 = 0.4907
  const details: Record<string, unknown> = {
    width: 1920,
    height: 1080,
    crop: { x: 100, y: 50, width: 900, height: 500 },
  };

  canonicalizeCropDetails(details, 1920, 1080);

  assert.ok(Math.abs((details.cropLeft as number) - 100 / 1920) < 1e-9);
  assert.ok(Math.abs((details.cropTop as number) - 50 / 1080) < 1e-9);
  assert.ok(Math.abs((details.cropRight as number) - 920 / 1920) < 1e-9);
  assert.ok(Math.abs((details.cropBottom as number) - 530 / 1080) < 1e-9);
  assert.equal("crop" in details, false, "legacy crop object must be removed");
});

test("legacy details.crop uses snapshot dimensions when details.width/height absent", () => {
  const details: Record<string, unknown> = {
    crop: { x: 100, y: 50, width: 900, height: 500 },
  };

  canonicalizeCropDetails(details, 1920, 1080);

  assert.ok(Math.abs((details.cropLeft as number) - 100 / 1920) < 1e-9);
  assert.ok(Math.abs((details.cropTop as number) - 50 / 1080) < 1e-9);
  assert.ok(Math.abs((details.cropRight as number) - 920 / 1920) < 1e-9);
  assert.ok(Math.abs((details.cropBottom as number) - 530 / 1080) < 1e-9);
});

test("full-frame legacy crop (x:0,y:0,w:media,h:media) becomes all-zero fractions", () => {
  const details: Record<string, unknown> = {
    width: 1920,
    height: 1080,
    crop: { x: 0, y: 0, width: 1920, height: 1080 },
  };

  canonicalizeCropDetails(details, 1920, 1080);

  assert.equal(details.cropLeft, 0);
  assert.equal(details.cropTop, 0);
  assert.equal(details.cropRight, 0);
  assert.equal(details.cropBottom, 0);
});

test("details without any crop are left unchanged", () => {
  const details = { src: "test.mp4", volume: 80 };
  const copy = { ...details };

  canonicalizeCropDetails(details, 1920, 1080);

  assert.deepEqual(details, copy);
});
