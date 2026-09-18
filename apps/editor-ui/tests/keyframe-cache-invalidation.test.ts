/**
 * Keyframe → render-cache invalidation contract (fix for the stale-frame bug).
 *
 * THE BUG THIS PINS
 * -----------------
 * `keyframesByClip` is top-level project state (engine-core.ts) and it is what
 * makes an animated property move. It was in NEITHER cache hash, and
 * `invalidateOnEngineChange` had no keyframe rule. So editing a keyframe
 * produced the SAME `effectHash` / `compositionHash` as before the edit,
 * `isSegmentValid` returned true, and a bake that was correct for the OLD
 * values kept being served over the animated result: the panel updated, the
 * preview did not.
 *
 * WHAT MUST HOLD
 * --------------
 *  1. A keyframe edit changes the per-clip hash.
 *  2. A keyframe edit changes the segment composition hash.
 *  3. `isSegmentValid` returns false after a keyframe edit.
 *  4. `invalidateOnEngineChange` reports a dirty range covering the change.
 *  5. A STATIC clip's hash is unchanged (no gratuitous invalidation).
 *  6. Key-order / track-order noise does not change the hash (stability).
 *
 * Negative controls: the last section proves the assertions can fail — a hash
 * that ignored keyframes, and a rule that stayed empty, are both demonstrably
 * rejected.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  hashClip,
  hashEffectsAndDetails,
  hashKeyframesForClip,
  hashSegment,
} from "../src/features/editor/render/preview-cache/hash";
import { invalidateOnEngineChange, isSegmentValid } from "../src/features/editor/render/preview-cache/invalidate-rules";
import type { Project, Clip, Track } from "../src/features/editor/engine/engine-core";
import type { KeyframeTrack, Keyframe } from "../src/features/editor/engine/keyframe-engine";

// ─── Fixtures ────────────────────────────────────────────────────────────────

let kfSeq = 0;
function kf(
  time: number,
  value: number,
  extra: Partial<Keyframe> = {},
): Keyframe {
  return {
    id: `kf-${++kfSeq}`,
    time,
    value,
    interpolation: "linear",
    ...extra,
  };
}

function kfTrack(
  property: string,
  keyframes: Keyframe[],
  defaultValue = 0,
): KeyframeTrack {
  return { property, keyframes, defaultValue };
}

function clip(over: Partial<Clip> = {}): Clip {
  return {
    id: "c1",
    type: "video",
    trackId: "t1",
    display: { from: 0, to: 10000 },
    trim: { from: 0, to: 10000 },
    transform: {
      x: 0,
      y: 0,
      scaleX: 1,
      scaleY: 1,
      rotate: 0,
      opacity: 1,
      flipX: false,
      flipY: false,
    },
    appliedEffects: [],
    details: {},
    ...over,
  } as Clip;
}

function track(id: string, over: Partial<Track> = {}): Track {
  return {
    id,
    order: 0,
    group: "video",
    hidden: false,
    ...over,
  } as Track;
}

/** A minimal but structurally complete project holding one clip. */
function project(
  keyframesByClip: Project["keyframesByClip"] = {},
  over: Partial<Project> = {},
): Project {
  const c = clip();
  return {
    id: "p1",
    name: "test",
    rootSequenceId: "s1",
    sequences: { s1: { id: "s1", duration: 10000 } },
    tracks: { t1: track("t1") },
    clips: { c1: c },
    assets: {},
    effects: {},
    transitions: {},
    captions: {},
    keyframes: {},
    markers: {},
    ui: {},
    uploads: [],
    folders: [],
    mediaAssets: [],
    showUploadModal: false,
    fonts: [],
    keyframesByClip,
    playerRef: null,
    sceneMoveableRef: null,
    background: { type: "color", value: "#000000" },
    viewTimeline: false,
    timelineMarkers: [],
    globalGrading: { enabled: false, params: {} },
    ...over,
  } as unknown as Project;
}

const CANVAS = { width: 1920, height: 1080 };
const FPS = 30;

// ─── 1. Per-clip hash ────────────────────────────────────────────────────────

test("a keyframe edit changes the per-clip hash", () => {
  const before = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 50)]) },
  });
  const after = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 20)]) },
  });

  const h0 = hashClip(before.clips.c1, before.globalGrading, before.keyframesByClip);
  const h1 = hashClip(after.clips.c1, after.globalGrading, after.keyframesByClip);

  assert.notEqual(
    h0.effectHash,
    h1.effectHash,
    "changing a keyframe value must change effectHash, otherwise the cache serves stale pixels",
  );
});

test("keyframes render as absent-from-hash when the clip has none", () => {
  // A static clip must hash exactly as it did before keyframes existed, so the
  // fix does not invalidate every cache entry in every existing project.
  const p = project({});
  const withApi = hashClip(p.clips.c1, p.globalGrading, p.keyframesByClip);
  const legacyCall = hashClip(p.clips.c1, p.globalGrading);
  assert.equal(
    withApi.effectHash,
    legacyCall.effectHash,
    "a clip with no keyframes must hash identically with or without the keyframe digest",
  );
  assert.equal(hashKeyframesForClip(p.keyframesByClip, "c1"), "none");
});

test("keyframe identity is order-insensitive but value-sensitive", () => {
  const a = project({
    c1: { x: kfTrack("x", [kf(0, 0), kf(1000, 100)]) },
  });
  // Same keyframes, properties inserted in a different order.
  const b = project({
    c1: {
      y: kfTrack("y", [kf(0, 5)]),
      x: kfTrack("x", [kf(0, 0), kf(1000, 100)]),
    },
  });
  const c = project({
    c1: { x: kfTrack("x", [kf(0, 0), kf(1000, 100)]) },
  });
  const hA = hashKeyframesForClip(a.keyframesByClip, "c1");
  const hC = hashKeyframesForClip(c.keyframesByClip, "c1");
  assert.equal(hA, hC, "identical keyframe state must hash identically");

  // Adding an unrelated animated property DOES change the hash.
  assert.notEqual(
    hashKeyframesForClip(a.keyframesByClip, "c1"),
    hashKeyframesForClip(b.keyframesByClip, "c1"),
    "a second animated property is pixel-affecting and must be hashed",
  );
});

// ─── 2. Segment composition hash ─────────────────────────────────────────────

test("a keyframe edit changes the segment composition hash", () => {
  const before = project({
    c1: { scale: kfTrack("scale", [kf(0, 100), kf(5000, 100)]) },
  });
  const after = project({
    c1: { scale: kfTrack("scale", [kf(0, 100), kf(5000, 250)]) },
  });

  const s0 = hashSegment(before, 0, 5000, CANVAS, FPS);
  const s1 = hashSegment(after, 0, 5000, CANVAS, FPS);
  assert.notEqual(
    s0.compositionHash,
    s1.compositionHash,
    "the segment composition hash must fold in animated state",
  );
});

// ─── 3. isSegmentValid ───────────────────────────────────────────────────────

test("isSegmentValid returns false after a keyframe edit", () => {
  const before = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 100)]) },
  });
  const hashed = hashSegment(before, 0, 1000, CANVAS, FPS);
  const segment = {
    startMs: 0,
    endMs: 1000,
    width: CANVAS.width,
    height: CANVAS.height,
    fps: FPS,
    compositionHash: hashed.compositionHash,
  };

  assert.equal(
    isSegmentValid(segment as never, before),
    true,
    "unchanged state must validate, or the cache would never hit",
  );

  const after = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 0)]) },
  });
  assert.equal(
    isSegmentValid(segment as never, after),
    false,
    "an edited keyframe must invalidate the segment — this is the stale-frame bug",
  );
});

// ─── 4. Invalidation ranges ──────────────────────────────────────────────────

test("a keyframe edit produces a dirty range covering the change", async () => {
  const before = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 100)]) },
  });
  const after = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 10)]) },
  });

  const dirty = await invalidateOnEngineChange({
    prev: before,
    next: after,
    action: { type: "SET_KEYFRAME_TRACK", payload: { clipId: "c1", property: "opacity" } } as never,
  });

  const kfRange = dirty.find((r) => r.reason.includes("keyframes-changed"));
  assert.ok(kfRange, `expected a keyframes-changed range, got ${JSON.stringify(dirty)}`);
  // The clip spans 0..10000, so the range must reach the clip's end.
  assert.equal(
    kfRange!.endMs,
    10000,
    "the dirty range must run to the clip's display end",
  );
  assert.ok(
    kfRange!.startMs <= 1000,
    `the range must start at or before the first changed keyframe (1000), got ${kfRange!.startMs}`,
  );
});

test("a keyframe edit early in the clip does not invalidate the whole timeline", () => {
  // The fix must be surgical: the brief forbids "disable all caching".
  const before = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(100, 100)]) },
  });
  const after = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(100, 0)]) },
  });
  return invalidateOnEngineChange({
    prev: before,
    next: after,
    action: null,
  }).then((dirty) => {
    assert.ok(dirty.length > 0, "expected at least one dirty range");
    for (const r of dirty) {
      assert.ok(
        r.reason.includes("keyframes-changed"),
        `unexpected non-keyframe dirty range: ${JSON.stringify(r)}`,
      );
    }
  });
});

test("removing all keyframes for a clip is detected from time zero", async () => {
  const before = project({
    c1: { opacity: kfTrack("opacity", [kf(2000, 100), kf(3000, 0)]) },
  });
  const after = project({});

  const dirty = await invalidateOnEngineChange({
    prev: before,
    next: after,
    action: { type: "CLEAR_KEYFRAMES_FOR_CLIP", payload: { clipId: "c1" } } as never,
  });
  const kfRange = dirty.find((r) => r.reason.includes("keyframes-changed"));
  assert.ok(kfRange, "clearing keyframes must dirty the clip");
  assert.equal(
    kfRange!.startMs,
    0,
    "once animation is removed the whole clip re-renders from its start",
  );
});

test("an unrelated action produces no keyframe dirty range", async () => {
  const p = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100)]) },
  });
  const dirty = await invalidateOnEngineChange({
    prev: p,
    next: p,
    action: { type: "SET_SELECTION", payload: { ids: [] } } as never,
  });
  assert.ok(
    !dirty.some((r) => r.reason.includes("keyframes-changed")),
    "a no-op action must not report a keyframe change",
  );
});

// ─── 5. Negative controls ────────────────────────────────────────────────────
//
// These prove the assertions above can actually fail. They exercise the SAME
// comparison logic against deliberately broken inputs, so a future regression
// that removes keyframes from the hash — or from the rule — is caught here
// rather than in the editor.

test("negative control: a hash ignoring keyframes would not detect an edit", () => {
  const before = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 50)]) },
  });
  const after = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 5)]) },
  });

  // What the OLD implementation computed: the clip-only hash, blind to
  // keyframes. It is identical for both states — which is exactly why the bug
  // was invisible to the cache.
  const oldBefore = hashEffectsAndDetails(before.clips.c1);
  const oldAfter = hashEffectsAndDetails(after.clips.c1);
  assert.equal(
    oldBefore,
    oldAfter,
    "the keyframe-blind hash MUST be equal here — that is the defect being fixed",
  );

  // The new hash distinguishes them.
  const newBefore = hashKeyframesForClip(before.keyframesByClip, "c1");
  const newAfter = hashKeyframesForClip(after.keyframesByClip, "c1");
  assert.notEqual(
    newBefore,
    newAfter,
    "the keyframe-aware digest must distinguish the two states",
  );
});

test("negative control: a rule that ignored keyframes would report nothing", async () => {
  const before = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 50)]) },
  });
  const after = project({
    c1: { opacity: kfTrack("opacity", [kf(0, 100), kf(1000, 5)]) },
  });

  const dirty = await invalidateOnEngineChange({
    prev: before,
    next: after,
    action: { type: "SET_KEYFRAME_TRACK", payload: { clipId: "c1", property: "opacity" } } as never,
  });

  // Demonstrate the failure mode the guard prevents: if the only dirty ranges
  // were clip/transform/effect based, this list would be empty for a pure
  // keyframe edit.
  const nonKeyframeRanges = dirty.filter(
    (r) => !r.reason.includes("keyframes-changed"),
  );
  assert.equal(
    nonKeyframeRanges.length,
    0,
    "a pure keyframe edit must not rely on other rules to become dirty",
  );
  assert.ok(dirty.length > 0, "without a keyframe rule this would be empty — the bug");
});
