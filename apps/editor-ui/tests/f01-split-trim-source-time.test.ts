/**
 * tests/f01-split-trim-source-time.test.ts
 *
 * F-01 — split/trim must resolve SOURCE boundaries through the clip's rate
 * and direction (the inverse of evaluation's resolve_source_time), not by
 * copying timeline deltas into trim. Mirrors the Rust tests in
 * octavius-core reducer/tests/trim_tests.rs (f01_*).
 *
 * RUN: node --import tsx --test tests/f01-split-trim-source-time.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  EngineStoreClass as EngineStore,
  createEmptyProject,
} from "../src/features/editor/engine/engine-core";
import type { Clip } from "../src/features/editor/engine/engine-core";
import { addClip, splitClip, linkClips } from "../src/features/editor/engine/commands";
import { computeTrimEdge } from "../src/features/editor/engine/trim-logic";

function freshStore(): EngineStore {
  return new EngineStore(createEmptyProject());
}

function makeClip(
  id: string,
  trackId: string,
  display: { from: number; to: number },
  trim: { from: number; to: number },
  details: Record<string, unknown> = {},
): Clip {
  return {
    id,
    type: "video",
    trackId,
    name: "Clip",
    display,
    trim,
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0,
      opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details,
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  };
}

function seed(store: EngineStore, clip: Clip): void {
  const trackId = Object.keys(store.getState().tracks)[0];
  store.dispatch(addClip({ ...clip, trackId }, trackId));
}

function pieces(store: EngineStore): Clip[] {
  return Object.values(store.getState().clips)
    .sort((a, b) => a.display.from - b.display.from);
}

test("F-01 split 1x forward unchanged", () => {
  const store = freshStore();
  seed(store, makeClip("a", "", { from: 0, to: 10000 }, { from: 0, to: 10000 }));
  store.dispatch(splitClip("a", 4000));
  const [first, second] = pieces(store);
  assert.deepEqual(first.trim, { from: 0, to: 4000 });
  assert.deepEqual(second.trim, { from: 4000, to: 10000 });
});

test("F-01 split 2x maps display delta through rate", () => {
  const store = freshStore();
  seed(store, makeClip("a", "", { from: 0, to: 5000 }, { from: 0, to: 10000 }, { playbackRate: 2 }));
  store.dispatch(splitClip("a", 2000));
  const [first, second] = pieces(store);
  assert.deepEqual(first.trim, { from: 0, to: 4000 });
  assert.deepEqual(first.display, { from: 0, to: 2000 });
  assert.deepEqual(second.trim, { from: 4000, to: 10000 });
  assert.deepEqual(second.display, { from: 2000, to: 5000 });
});

test("F-01 split 0.5x maps display delta through rate", () => {
  const store = freshStore();
  seed(store, makeClip("a", "", { from: 0, to: 10000 }, { from: 0, to: 5000 }, { playbackRate: 0.5 }));
  store.dispatch(splitClip("a", 4000));
  const [first, second] = pieces(store);
  assert.deepEqual(first.trim, { from: 0, to: 2000 });
  assert.deepEqual(second.trim, { from: 2000, to: 5000 });
});

test("F-01 split reverse mirrors boundary inside trim window", () => {
  const store = freshStore();
  seed(store, makeClip("a", "", { from: 0, to: 10000 }, { from: 0, to: 10000 }, { reverse: true }));
  store.dispatch(splitClip("a", 4000));
  const [first, second] = pieces(store);
  assert.deepEqual(first.trim, { from: 6000, to: 10000 });
  assert.deepEqual(first.display, { from: 0, to: 4000 });
  assert.deepEqual(second.trim, { from: 0, to: 6000 });
  assert.deepEqual(second.display, { from: 4000, to: 10000 });
});

test("F-01 split reverse at 2x combines rate and mirror", () => {
  const store = freshStore();
  seed(store, makeClip("a", "", { from: 0, to: 5000 }, { from: 0, to: 10000 }, { reverse: true, playbackRate: 2 }));
  store.dispatch(splitClip("a", 2000));
  const [first, second] = pieces(store);
  assert.deepEqual(first.trim, { from: 6000, to: 10000 });
  assert.deepEqual(second.trim, { from: 0, to: 6000 });
});

test("F-01 split at exact boundaries is declined", () => {
  const store = freshStore();
  seed(store, makeClip("a", "", { from: 0, to: 5000 }, { from: 0, to: 10000 }, { playbackRate: 2 }));
  store.dispatch(splitClip("a", 0));
  store.dispatch(splitClip("a", 5000));
  assert.equal(Object.keys(store.getState().clips).length, 1, "clip intact");
});

test("F-01 split linked pair stays in sync at 2x", () => {
  const store = freshStore();
  const state = store.getState();
  const trackIds = Object.keys(state.tracks);
  const v = makeClip("v", trackIds[0], { from: 0, to: 5000 }, { from: 0, to: 10000 }, { playbackRate: 2 });
  const a = makeClip("a", trackIds[trackIds.length - 1] ?? trackIds[0], { from: 0, to: 5000 }, { from: 0, to: 10000 }, { playbackRate: 2 });
  store.dispatch(addClip(v, v.trackId));
  store.dispatch(addClip(a, a.trackId));
  store.dispatch(linkClips(["v", "a"]));
  store.dispatch(splitClip("v", 2000));
  const all = Object.values(store.getState().clips);
  assert.equal(all.length, 4, "both linked clips split");
  for (const c of all) {
    if (c.display.from === 0) assert.deepEqual(c.trim, { from: 0, to: 4000 });
    else assert.deepEqual(c.trim, { from: 4000, to: 10000 });
  }
});

test("F-01 trim edge 2x derives display through rate", () => {
  const clip = makeClip("a", "t1", { from: 0, to: 5000 }, { from: 0, to: 10000 }, { playbackRate: 2 });
  const right = computeTrimEdge({ a: clip }, {}, {
    clipId: "a", edge: "right", newTrim: { from: 0, to: 6000 }, ripple: false,
  });
  assert.deepEqual(right.clips.a.trim, { from: 0, to: 6000 });
  assert.deepEqual(right.clips.a.display, { from: 0, to: 3000 });

  const left = computeTrimEdge({ a: clip }, {}, {
    clipId: "a", edge: "left", newTrim: { from: 4000, to: 10000 }, ripple: false,
  });
  assert.deepEqual(left.clips.a.trim, { from: 4000, to: 10000 });
  assert.deepEqual(left.clips.a.display, { from: 2000, to: 5000 });
});

test("F-01 trim edge reverse follows display edges", () => {
  const clip = makeClip("a", "t1", { from: 0, to: 10000 }, { from: 0, to: 10000 }, { reverse: true });
  const head = computeTrimEdge({ a: clip }, {}, {
    clipId: "a", edge: "left", newTrim: { from: 0, to: 8000 }, ripple: false,
  });
  assert.deepEqual(head.clips.a.trim, { from: 0, to: 8000 });
  assert.deepEqual(head.clips.a.display, { from: 2000, to: 10000 });

  const tail = computeTrimEdge({ a: clip }, {}, {
    clipId: "a", edge: "right", newTrim: { from: 2000, to: 10000 }, ripple: false,
  });
  assert.deepEqual(tail.clips.a.trim, { from: 2000, to: 10000 });
  assert.deepEqual(tail.clips.a.display, { from: 0, to: 8000 });
});

test("F-01 trim edge linked partner uses its own rate", () => {
  const v = { ...makeClip("v", "t1", { from: 0, to: 5000 }, { from: 0, to: 10000 }, { playbackRate: 2 }), linkGroupId: "g1" };
  const a = { ...makeClip("a", "t2", { from: 0, to: 5000 }, { from: 0, to: 10000 }, { playbackRate: 2 }), linkGroupId: "g1" };
  const res = computeTrimEdge({ v, a }, {}, {
    clipId: "v", edge: "right", newTrim: { from: 0, to: 6000 }, ripple: false,
  });
  assert.equal(res.clips.v.display.to, 3000);
  assert.equal(res.clips.a.trim.to, 6000);
  assert.equal(res.clips.a.display.to, 3000, "partner display stays in sync");
});
