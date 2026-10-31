/**
 * Canonicalization extension tests — spec §Phase 7 / §39.
 *
 * Verifies:
 *   - Bezier handles and per-segment interpolation survive snapshot
 *     canonicalization (never silently discarded).
 *   - Canonical "effect.{effectId}.{param}" tracks pass through WITHOUT
 *     warnings (they are first-class, not unknown).
 *   - scale expansion remains numeric under typed keyframe values.
 */
import { test, mock } from "node:test";
import assert from "node:assert/strict";
import { canonicalizeClipKeyframes } from "../src/features/editor/render/export/snapshot-canonicalize";
import type { KeyframeTrack, Keyframe } from "../src/features/editor/engine/engine-core";
import type { ExportClip } from "../src/features/editor/render/export/types";

function makeClip(overrides?: Partial<ExportClip>): ExportClip {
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
    ...overrides,
  };
}

function kf(partial: Partial<Keyframe> & { time: number; value: number }): Keyframe {
  return { id: `kf-${partial.time}`, interpolation: "linear", ...partial } as Keyframe;
}

// ─── Handles & per-segment interpolation ─────────────────────────────────────

test("bezier handles are preserved through canonicalization", () => {
  const track: KeyframeTrack = {
    property: "positionX",
    keyframes: [
      kf({
        time: 0, value: 0, interpolation: "bezier",
        outHandle: [0.3, 0.1], inHandle: [0.7, 0.9],
        handles: { in: [0.25, 0], out: [0.75, 1] },
      }),
      kf({ time: 1000, value: 500 }),
    ],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { positionX: track }, makeClip());
  const emitted = out.x.keyframes[0];
  assert.deepEqual(emitted.outHandle, [0.3, 0.1]);
  assert.deepEqual(emitted.inHandle, [0.7, 0.9]);
  // Legacy whole-keyframe handles also preserved.
  assert.deepEqual((emitted as any).handles, { in: [0.25, 0], out: [0.75, 1] });
});

test("outgoing/incoming interpolation overrides are preserved", () => {
  const track: KeyframeTrack = {
    property: "rotation",
    keyframes: [
      kf({
        time: 0, value: 0, interpolation: "linear",
        outgoingInterpolation: "ease-in", incomingInterpolation: "ease-out",
      }),
      kf({ time: 1000, value: 90 }),
    ],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { rotation: track }, makeClip());
  const emitted = out.rotate.keyframes[0] as any;
  assert.equal(emitted.outgoingInterpolation, "ease-in");
  assert.equal(emitted.incomingInterpolation, "ease-out");
});

// ─── effect.* passthrough ────────────────────────────────────────────────────

test("canonical effect param tracks pass through WITHOUT warnings", () => {
  const warnCalls: string[] = [];
  const originalWarn = console.warn;
  console.warn = (...args: unknown[]) => { warnCalls.push(args.join(" ")); };
  try {
    const property = "effect.gaussian-blur_123.bluriness";
    const track: KeyframeTrack = {
      property,
      keyframes: [kf({ time: 0, value: 0 }), kf({ time: 1000, value: 80 })],
      defaultValue: 0,
    };
    const out = canonicalizeClipKeyframes(
      "clip-1",
      { [property]: track },
      makeClip({
        appliedEffects: [{
          id: "gaussian-blur_123",
          kind: "gaussian-blur",
          params: { bluriness: 0 },
          enabled: true,
        }],
      })
    );
    assert.ok(out[property], "effect.* track must be preserved");
    assert.equal(out[property].keyframes.length, 2);
    assert.equal(out[property].keyframes[1].value, 80);
    const kfWarnings = warnCalls.filter((w) => w.includes("[Snapshot]") && w.includes(property));
    assert.equal(kfWarnings.length, 0, `unexpected warnings: ${kfWarnings.join(" | ")}`);
  } finally {
    console.warn = originalWarn;
  }
});

test("nested dotted lumetri effect param tracks pass through intact", () => {
  const property = "effect.cc-lumetri_1.basicCorrection.whiteBalance.temperature";
  const track: KeyframeTrack = {
    property,
    keyframes: [kf({ time: 0, value: -50 }), kf({ time: 2000, value: 50 })],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { [property]: track }, makeClip());
  assert.ok(out[property]);
  assert.deepEqual(out[property].keyframes.map((k) => k.value), [-50, 50]);
});

test("discrete boolean effect tracks keep boolean values (no numeric coercion)", () => {
  const property = "effect.adjust-extract_1.invert";
  const track: KeyframeTrack = {
    property,
    keyframes: [
      { id: "b1", time: 0, value: false as any, interpolation: "hold" },
      { id: "b2", time: 1000, value: true as any, interpolation: "hold" },
    ],
    defaultValue: 0,
  };
  const out = canonicalizeClipKeyframes("clip-1", { [property]: track }, makeClip());
  assert.equal(out[property].keyframes[0].value, false);
  assert.equal(out[property].keyframes[1].value, true);
});

// ─── Numeric invariants still hold ──────────────────────────────────────────

test("scale expansion stays numeric after typed-value widening", () => {
  const track: KeyframeTrack = {
    property: "scale",
    keyframes: [kf({ time: 0, value: 100 }), kf({ time: 1000, value: 200 })],
    defaultValue: 100,
  };
  const out = canonicalizeClipKeyframes("clip-1", { scale: track }, makeClip());
  assert.deepEqual(out.scaleX.keyframes.map((k) => k.value), [1, 2]);
  assert.deepEqual(out.scaleY.keyframes.map((k) => k.value), [1, 2]);
});

test("mask property keyframes are normalized into element fractions", () => {
  const maskId = "mask_test";
  const tracks: Record<string, KeyframeTrack> = {
    [`mask.${maskId}.opacity`]: {
      property: `mask.${maskId}.opacity`,
      keyframes: [kf({ time: 0, value: 80 })],
      defaultValue: 100,
    },
    [`mask.${maskId}.feather`]: {
      property: `mask.${maskId}.feather`,
      keyframes: [kf({ time: 0, value: 192 })],
      defaultValue: 0,
    },
    [`mask.${maskId}.positionX`]: {
      property: `mask.${maskId}.positionX`,
      keyframes: [kf({ time: 0, value: 960 })],
      defaultValue: 0,
    },
    [`mask.${maskId}.positionY`]: {
      property: `mask.${maskId}.positionY`,
      keyframes: [kf({ time: 0, value: 540 })],
      defaultValue: 0,
    },
    [`mask.${maskId}.rotation`]: {
      property: `mask.${maskId}.rotation`,
      keyframes: [kf({ time: 0, value: 45 })],
      defaultValue: 0,
    },
    [`mask.${maskId}.a`]: {
      property: `mask.${maskId}.a`,
      keyframes: [kf({ time: 0, value: 1.0 })],
      defaultValue: 1.0,
    },
  };

  const out = canonicalizeClipKeyframes("clip-1", tracks, makeClip(), 1920, 1080);
  assert.equal(out[`mask.${maskId}.opacity`].keyframes[0].value, 0.8);
  assert.equal(out[`mask.${maskId}.feather`].keyframes[0].value, 0.1);
  assert.equal(out[`mask.${maskId}.positionX`].keyframes[0].value, 0.5);
  assert.equal(out[`mask.${maskId}.positionY`].keyframes[0].value, 0.5);
  assert.equal(out[`mask.${maskId}.rotation`].keyframes[0].value, 45);
  assert.equal(out[`mask.${maskId}.a`].keyframes[0].value, 1.0);
});
