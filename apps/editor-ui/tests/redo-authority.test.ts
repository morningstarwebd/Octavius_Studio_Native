import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip } from "../src/features/editor/engine/engine-core";
import { addClip, addTrack, moveClip } from "../src/features/editor/engine/commands";

/**
 * F2/F3: redo must restore the recorded result instead of re-executing the
 * command, and a redo that the reducer declines must not create a phantom
 * undo entry.
 */

function seeded() {
  const store = new EngineStoreClass();
  const track = createTrack("caption");
  store.dispatch(addTrack(track));
  const clip: Clip = {
    id: "c1",
    type: "caption",
    trackId: track.id,
    name: "Caption",
    display: { from: 0, to: 1000 },
    trim: { from: 0, to: 1000 },
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
      flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: { text: "hello" },
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  };
  store.dispatch(addClip(clip, track.id));
  return { store, clip };
}

test("F2: redo restores the recorded result even if the command payload changed", () => {
  const { store, clip } = seeded();
  const command = moveClip(clip.id, 500);
  store.dispatch(command);
  const after = store.getState();
  assert.equal(after.clips[clip.id].display.from, 500);

  // A consumer mutates the command it dispatched; history must not depend on it.
  (command as { payload: { newStart: number } }).payload.newStart = 9999;

  store.undo();
  assert.equal(store.getState().clips[clip.id].display.from, 0);

  store.redo();
  assert.equal(store.getState(), after, "redo must restore the recorded state, not re-execute");
  assert.equal(store.getState().clips[clip.id].display.from, 500);

  // And the restored entry is still undoable.
  store.undo();
  assert.equal(store.getState().clips[clip.id].display.from, 0);
});

test("F3: a declined param_diff redo does not push a phantom undo entry", () => {
  const store = new EngineStoreClass();
  (store as unknown as { future: unknown[] }).future = [{
    kind: "param_diff",
    clipId: "missing",
    effectId: "fx",
    beforeParams: {},
    afterParams: { gainDb: 6 },
    command: { type: "UPDATE_EFFECT", payload: { clipId: "missing", effectId: "fx", params: { gainDb: 6 } } },
  }];

  assert.equal(store.canRedo, true);
  store.redo();
  assert.equal(store.canUndo, false, "declined redo must not create an undo entry");
  assert.equal(store.canRedo, false, "the declined redo is consumed");
});

test("param_diff redo still restores the recorded after params", () => {
  const store = new EngineStoreClass();
  const track = createTrack("audio");
  store.dispatch(addTrack(track));
  const clip: Clip = {
    id: "a1",
    type: "audio",
    trackId: track.id,
    name: "Audio",
    display: { from: 0, to: 1000 },
    trim: { from: 0, to: 1000 },
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
      flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: {},
    appliedEffects: [{ id: "fx", kind: "gain", params: { gainDb: 0 }, enabled: true }],
    effectIds: [],
    keyframeIds: [],
  };
  store.dispatch(addClip(clip, track.id));
  store.dispatch({ type: "UPDATE_EFFECT", payload: { clipId: "a1", effectId: "fx", params: { gainDb: 6 } } });

  store.undo();
  assert.equal(store.getState().clips.a1.appliedEffects[0].params.gainDb, 0);
  store.redo();
  assert.equal(store.getState().clips.a1.appliedEffects[0].params.gainDb, 6);
});
