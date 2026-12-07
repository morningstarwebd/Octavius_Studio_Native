import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip } from "../src/features/editor/engine/engine-core";
import { addClip, addTrack, updateTransform } from "../src/features/editor/engine/commands";

/**
 * F1 reproduction: UPDATE_CLIP without a details payload used to `delete`
 * from the previous state's details object, mutating the undo snapshot.
 */

function captionClip(id: string, trackId: string): Clip {
  return {
    id,
    type: "caption",
    trackId,
    name: "Caption",
    display: { from: 0, to: 1000 },
    trim: { from: 0, to: 1000 },
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
      flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: { text: "hello", appliedEffects: [{ id: "stale" }] },
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  };
}

function seeded() {
  const store = new EngineStoreClass();
  const track = createTrack("caption");
  store.dispatch(addTrack(track));
  const clip = captionClip("c1", track.id);
  store.dispatch(addClip(clip, track.id));
  return { store, clip };
}

test("UPDATE_CLIP without details does not mutate the previous snapshot", () => {
  const { store, clip } = seeded();
  const previous = store.getState().clips[clip.id].details;
  const previousKeys = Object.keys(previous).sort();

  store.dispatch(updateTransform(clip.id, { x: 10 }));

  assert.deepEqual(
    Object.keys(previous).sort(),
    previousKeys,
    "the previous details object was mutated by the next command",
  );
  assert.deepEqual(previous, { text: "hello", appliedEffects: [{ id: "stale" }] });
});

test("undo restores details that the update would have stripped", () => {
  const { store, clip } = seeded();
  store.dispatch(updateTransform(clip.id, { x: 10 }));
  store.undo();

  const restored = store.getState().clips[clip.id].details;
  assert.ok("appliedEffects" in restored, "undo snapshot lost a key to in-place mutation");
  assert.deepEqual(restored.appliedEffects, [{ id: "stale" }]);
  assert.equal(store.getState().clips[clip.id].transform.x, 0);
});

test("the forward state still strips appliedEffects from details", () => {
  const { store, clip } = seeded();
  store.dispatch(updateTransform(clip.id, { x: 10 }));
  const next = store.getState().clips[clip.id].details;
  assert.equal("appliedEffects" in next, false, "forward-state sanitization must be preserved");
  assert.equal(next.text, "hello");
});
