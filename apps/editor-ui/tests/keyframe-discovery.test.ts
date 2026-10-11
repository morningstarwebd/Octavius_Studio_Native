/**
 * Animated-property discovery tests — Dynamic Keyframe Panel §2.
 *
 * The panel must be DATA-DRIVEN: groups/labels/ranges derive from the actual
 * keyframe tracks + property registry + applied effects. These tests pin
 * that contract (no per-effect conditionals in UI).
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { engineStore } from "../src/features/editor/engine/engine-core";
import {
  hydrateFromProject,
  getAnimatedPropertiesForClip,
  getKeyframesDirect,
} from "../src/features/editor/store/use-keyframe-store";
import { addClip, applyEffect } from "../src/features/editor/engine/commands";

const CLIP = "disc-clip-1";
const EFFECT_ID = "gaussian-blur_disc-1";

function seedClip() {
  const state = engineStore.getState() as {
    tracks: Record<string, { id: string }>;
    clips: Record<string, unknown>;
  };
  const trackId = Object.keys(state.tracks)[0];
  engineStore.dispatch(
    addClip(
      {
        id: CLIP,
        type: "video",
        trackId,
        name: "Discovery",
        display: { from: 0, to: 10000 },
        trim: { from: 0, to: 10000 },
        transform: {
          x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0,
          opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
        },
        details: {},
        appliedEffects: [],
        effectIds: [],
        keyframeIds: [],
      },
      trackId
    )
  );
  // Attach a gaussian blur instance whose NAME the discovery must resolve.
  engineStore.dispatch(applyEffect(CLIP, "gaussian-blur", { bluriness: 0 }, EFFECT_ID));
}

function seedTracks(tracks: Record<string, unknown>) {
  hydrateFromProject({ [CLIP]: tracks as never });
}

test("discovery lists built-in animated properties under motion with registry labels", () => {
  seedClip();
  seedTracks({
    opacity: {
      property: "opacity",
      defaultValue: 100,
      keyframes: [{ id: "k1", time: 0, value: 50, interpolation: "linear" }],
    },
  });
  const found = getAnimatedPropertiesForClip(CLIP);
  const op = found.find((p) => p.path === "opacity");
  assert.ok(op, "opacity discovered");
  assert.equal(op!.group, "motion");
  assert.equal(op!.label, "Opacity");
  assert.equal(op!.def.min, 0);
  assert.equal(op!.def.max, 100);
});

test("discovery resolves effect param names through the effect catalogue", () => {
  seedTracks({
    [`effect.${EFFECT_ID}.bluriness`]: {
      property: `effect.${EFFECT_ID}.bluriness`,
      defaultValue: 0,
      keyframes: [
        { id: "g1", time: 0, value: 5, interpolation: "linear" },
        { id: "g2", time: 2000, value: 60, interpolation: "bezier" },
      ],
    },
  });
  const found = getAnimatedPropertiesForClip(CLIP);
  const blur = found.find((p) => p.path === `effect.${EFFECT_ID}.bluriness`);
  assert.ok(blur, "effect param discovered");
  assert.equal(blur!.group, "effects");
  assert.equal(blur!.effectId, EFFECT_ID);
  assert.equal(
  	blur!.effectName,
  	"Gaussian Blur [Rust]",
  	"display name resolved via catalogue (with the adopted [Rust] badge)",
  );
  assert.equal(blur!.label, "Bluriness", "param label from EffectControl schema");
  assert.equal(blur!.def.min, 0);
  assert.equal(blur!.def.max, 100);
  assert.equal(blur!.def.valueType, "number");
});

test("discovery marks discrete domains for toggle/select controls", () => {
  seedTracks({
    [`effect.${EFFECT_ID}.repeatEdgePixels`]: {
      property: `effect.${EFFECT_ID}.repeatEdgePixels`,
      defaultValue: 0,
      keyframes: [
        { id: "b1", time: 0, value: false, interpolation: "hold" },
        { id: "b2", time: 1000, value: true, interpolation: "hold" },
      ],
    },
  });
  const found = getAnimatedPropertiesForClip(CLIP);
  const rep = found.find((p) => p.path === `effect.${EFFECT_ID}.repeatEdgePixels`);
  assert.ok(rep);
  assert.equal(rep!.def.valueType, "boolean");
  assert.equal(rep!.def.discrete, true);
});

test("unknown effect params still surface with permissive defaults", () => {
  seedTracks({
    "effect.ghost_1.mystery": {
      property: "effect.ghost_1.mystery",
      defaultValue: 0,
      keyframes: [{ id: "m1", time: 0, value: 1, interpolation: "linear" }],
    },
  });
  const found = getAnimatedPropertiesForClip(CLIP);
  const m = found.find((p) => p.path === "effect.ghost_1.mystery");
  assert.ok(m, "unknown param never hidden");
  assert.equal(m!.group, "effects");
  assert.equal(m!.label, "mystery");
});

test("empty tracks are NOT listed (panel stays clean)", () => {
  seedTracks({
    scale: { property: "scale", defaultValue: 100, keyframes: [] },
  });
  const found = getAnimatedPropertiesForClip(CLIP);
  assert.equal(found.length, 0);
});

test("clips without any keyframe data return an empty list", () => {
  seedTracks({});
  assert.deepEqual(getAnimatedPropertiesForClip("no-such-clip"), []);
});

// Leave global singleton state tidy for other assertions in this file.
test("cleanup hydration", () => {
  hydrateFromProject({});
  assert.deepEqual(Object.keys(getKeyframesDirect()), []);
});
