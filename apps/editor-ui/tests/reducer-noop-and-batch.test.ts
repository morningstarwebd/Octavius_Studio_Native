import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip } from "../src/features/editor/engine/engine-core";
import { addClip, addTrack } from "../src/features/editor/engine/commands";

/**
 * F4: cancelBatch must decrement the batch depth, not collapse nested batches.
 * F5: no-op effect commands must return the same state so they cost no undo entry.
 */

function seeded() {
  const store = new EngineStoreClass();
  const track = createTrack("video");
  store.dispatch(addTrack(track));
  const clip: Clip = {
    id: "c1",
    type: "video",
    trackId: track.id,
    name: "Clip",
    display: { from: 0, to: 1000 },
    trim: { from: 0, to: 1000 },
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
      flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: {},
    appliedEffects: [{ id: "fx", kind: "gain", params: { gainDb: 0, nested: { a: 1 } }, enabled: true }],
    effectIds: [],
    keyframeIds: [],
  };
  store.dispatch(addClip(clip, track.id));
  return { store, clip, track };
}

const historyLength = (store: EngineStoreClass): number =>
  (store as unknown as { past: unknown[] }).past.length;

test("F5: REMOVE_EFFECT with an unknown id changes nothing and costs no undo entry", () => {
  const { store, clip } = seeded();
  const before = store.getState();
  const history = historyLength(store);
  store.dispatch({ type: "REMOVE_EFFECT", payload: { clipId: clip.id, effectId: "missing" } });
  assert.equal(store.getState(), before);
  assert.equal(historyLength(store), history);
});

test("F5: UPDATE_EFFECT with an unknown id changes nothing", () => {
  const { store, clip } = seeded();
  const before = store.getState();
  const history = historyLength(store);
  store.dispatch({ type: "UPDATE_EFFECT", payload: { clipId: clip.id, effectId: "missing", params: { gainDb: 6 } } });
  assert.equal(store.getState(), before);
  assert.equal(historyLength(store), history);
});

test("F5: UPDATE_EFFECT with unchanged nested params changes nothing", () => {
  const { store, clip } = seeded();
  const before = store.getState();
  const history = historyLength(store);
  store.dispatch({ type: "UPDATE_EFFECT", payload: { clipId: clip.id, effectId: "fx", params: { nested: { a: 1 } } } });
  assert.equal(store.getState(), before);
  assert.equal(historyLength(store), history);
});

test("F5: a real UPDATE_EFFECT still applies and undoes", () => {
  const { store, clip } = seeded();
  store.dispatch({ type: "UPDATE_EFFECT", payload: { clipId: clip.id, effectId: "fx", params: { nested: { a: 2 } } } });
  assert.equal((store.getState().clips[clip.id].appliedEffects[0].params.nested as { a: number }).a, 2);
  assert.equal(store.canUndo, true);
  store.undo();
  assert.equal((store.getState().clips[clip.id].appliedEffects[0].params.nested as { a: number }).a, 1);
});

test("F5: TOGGLE_EFFECT to the current enabled value changes nothing", () => {
  const { store, clip } = seeded();
  const before = store.getState();
  const history = historyLength(store);
  store.dispatch({ type: "TOGGLE_EFFECT", payload: { clipId: clip.id, effectId: "fx", enabled: true } });
  assert.equal(store.getState(), before);
  assert.equal(historyLength(store), history);

  store.dispatch({ type: "TOGGLE_EFFECT", payload: { clipId: clip.id, effectId: "fx", enabled: false } });
  assert.equal(store.getState().clips[clip.id].appliedEffects[0].enabled, false);
  assert.equal(historyLength(store), history + 1);
});

test("F4: cancelling an inner batch leaves the outer batch recording", () => {
  const store = new EngineStoreClass();
  const outer = createTrack("video");
  const inner = createTrack("audio");

  store.beginBatch();
  store.dispatch(addTrack(outer));
  store.beginBatch();
  store.dispatch(addTrack(inner));
  store.cancelBatch();
  store.endBatch("outer gesture");

  assert.equal(store.canUndo, true, "the outer batch must still record one entry");
  store.undo();
  assert.equal(store.getState().tracks[outer.id], undefined);
  assert.equal(store.getState().tracks[inner.id], undefined, "one undo reverts the whole outer batch");
});

test("F4: cancelBatch with a snapshot rolls back and records nothing", () => {
  const store = new EngineStoreClass();
  const before = store.getState();
  store.beginBatch();
  store.dispatch(addTrack(createTrack("video")));
  store.cancelBatch(before);
  assert.equal(store.getState(), before);
  assert.equal(store.canUndo, false);
});
