import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip, Transition } from "../src/features/editor/engine/engine-core";
import {
  addClip,
  addMarker,
  addTrack,
  clearAll,
  removeTrack,
  setKeyframeTrack,
} from "../src/features/editor/engine/commands";
import type { KeyframeTrack } from "../src/features/editor/engine/keyframe-engine";

/**
 * F6 — whole-project command parity (TypeScript side).
 *
 * The Rust reducer treats whole-project commands as *cascading*: when a clip
 * dies, everything that referenced it dies with it.
 *
 *   CLEAR_ALL   (reduce.rs:172-188) clears clips, tracks, sequences,
 *               transitions, keyframes_by_clip, timeline_markers and markers.
 *   REMOVE_TRACK(reduce.rs:34-48)  cascades keyframes AND transitions for the
 *               doomed clips.
 *
 * The TS reducer did neither, leaving dangling references after the command.
 * These tests assert the TS side agrees with the Rust contract. They fail
 * against the pre-F6 TS behavior.
 */

const KEYFRAME_TRACK: KeyframeTrack = {
  property: "opacity",
  keyframes: [{ id: "kf1", time: 100, value: 0.5, interpolation: "linear" }],
  defaultValue: 1,
};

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
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  };
  store.dispatch(addClip(clip, track.id));
  store.dispatch(setKeyframeTrack(clip.id, "opacity", KEYFRAME_TRACK));
  return { store, clip, track };
}

test("F6: CLEAR_ALL drops keyframe tracks so no keyframe outlives its clip", () => {
  const { store, clip } = seeded();
  assert.ok(store.getState().keyframesByClip[clip.id], "precondition: keyframes exist");

  store.dispatch(clearAll());

  assert.deepEqual(
    store.getState().keyframesByClip,
    {},
    "CLEAR_ALL must clear keyframesByClip (native: project.keyframes_by_clip.clear())",
  );
});

test("F6: CLEAR_ALL drops the live timeline marker array", () => {
  const store = new EngineStoreClass();
  // The live marker array is `timelineMarkers`; `markers` is the dead map that
  // the old reducer cleared instead (see reduce.rs:179-183 unification note).
  store.dispatch(
    addMarker({ id: "m1", timeMs: 0, label: "Mark", color: "color1", type: "sequence" }),
  );

  assert.equal(store.getState().timelineMarkers.length, 1, "precondition: marker exists");

  store.dispatch(clearAll());

  assert.deepEqual(
    store.getState().timelineMarkers,
    [],
    "CLEAR_ALL must clear timelineMarkers (native: project.timeline_markers.clear())",
  );
});

test("F6: REMOVE_TRACK drops keyframe tracks of the clips it deletes", () => {
  const { store, clip, track } = seeded();

  store.dispatch(removeTrack(track.id));

  assert.equal(store.getState().clips[clip.id], undefined, "clip is deleted");
  assert.equal(
    store.getState().keyframesByClip[clip.id],
    undefined,
    "REMOVE_TRACK must cascade keyframes (native: cascade_keyframes_by_clip_delete)",
  );
});

test("F6: REMOVE_TRACK drops transitions whose endpoints were deleted", () => {
  const { store, clip, track } = seeded();
  const transition: Transition = {
    id: "t1",
    kind: "crossfade",
    outgoingClipId: clip.id,
    incomingClipId: null,
    placement: "OUT",
    durationMs: 250,
    alignment: "center",
    easing: "linear",
    params: {},
    reverse: false,
    handles: { leftAvailableMs: 0, rightAvailableMs: 0, warning: false },
  };
  const withTransition = new EngineStoreClass({
    ...store.getState(),
    transitions: { [transition.id]: transition },
  });

  assert.ok(withTransition.getState().transitions[transition.id], "precondition: transition exists");

  withTransition.dispatch(removeTrack(track.id));

  assert.equal(
    withTransition.getState().transitions[transition.id],
    undefined,
    "REMOVE_TRACK must cascade transitions (native: cascade_transitions_delete)",
  );
});
