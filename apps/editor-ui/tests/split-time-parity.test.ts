/**
 * tests/split-time-parity.test.ts
 *
 * Split partition invariants, separate from reverse-seek semantics.
 * A split must partition the source range exactly: the pieces' trims are
 * contiguous and their total duration equals the original.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import { EngineStore, createEmptyProject, type Clip } from "../src/features/editor/engine/engine-core";

const TRANSFORM = {
  x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
  flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
};

function makeClip(id: string, trackId: string, reverse: boolean): Clip {
  return {
    id,
    trackId,
    type: "video",
    name: id,
    display: { from: 0, to: 4000 },
    trim: { from: 0, to: 4000 },
    details: { opacity: 100, ...(reverse ? { reverse: true } : {}) },
    transform: TRANSFORM,
    sourceDuration: 10,
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  };
}

function splitAndCheck(reverse: boolean) {
  const store = new EngineStore(createEmptyProject({ name: "SplitParity" }));
  const track = Object.values(store.getState().tracks).find((t) => t.type === "video");
  assert.ok(track, "empty project must have a video track");
  store.dispatch({ type: "ADD_CLIP", payload: { clip: makeClip("c1", track.id, reverse), trackId: track.id } });
  store.dispatch({ type: "SPLIT_CLIP", payload: { clipId: "c1", splitTimeMs: 1500 } });

  const pieces = Object.values(store.getState().clips).sort((a, b) => a.display.from - b.display.from);
  assert.equal(pieces.length, 2, "split must produce two pieces");
  const [first, second] = pieces;

  // Partition invariant: total source duration is preserved.
  const total = pieces.reduce((sum, c) => sum + (c.trim.to - c.trim.from), 0);
  assert.ok(Math.abs(total - 4000) < 1e-6, `trims must partition the source, got ${total}`);

  // The pieces meet at exactly one boundary with no gap or overlap.
  const meets =
    Math.abs(first.trim.to - second.trim.from) < 1e-6 ||
    Math.abs(first.trim.from - second.trim.to) < 1e-6;
  assert.ok(meets, `pieces must meet at the boundary: ${JSON.stringify([first.trim, second.trim])}`);

  if (!reverse) {
    assert.equal(first.trim.from, 0);
    assert.equal(second.trim.to, 4000);
  } else {
    // Reverse playback consumes the source from its end: the earlier
    // displayed piece owns the tail of the source range.
    assert.equal(first.trim.to, 4000, "reverse: first displayed piece owns the source end");
    assert.equal(second.trim.from, 0, "reverse: last displayed piece owns the source start");
  }
}

test("split partitions the source range - forward", () => splitAndCheck(false));
test("split partitions the source range - reverse", () => splitAndCheck(true));
