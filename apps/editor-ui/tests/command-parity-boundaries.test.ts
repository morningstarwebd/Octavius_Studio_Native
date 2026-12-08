import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip, Transition } from "../src/features/editor/engine/engine-core";
import {
  addClip,
  addTrack,
  mergeClips,
  setKeyframeTrack,
  splitClip,
  unmergeClip,
} from "../src/features/editor/engine/commands";
import type { KeyframeTrack } from "../src/features/editor/engine/keyframe-engine";

/**
 * F6 — SPLIT / MERGE / UNMERGE boundary and keyframe-bag parity (TS side).
 *
 * Native contract:
 *   SPLIT   — entrance role -> left piece, exit role -> right piece
 *             (`plan_transition_actions`, clips.rs:373-380)
 *   MERGE   — first.entrance -> merged, first.exit -> lost,
 *             second.exit -> merged, second.entrance -> lost (clips.rs:500-517);
 *             both keyframe bags fold into the compound, second shifted by
 *             `second.from - first.from` (clips.rs:518-523)
 *   UNMERGE — entrance -> first child, exit -> last child; the compound bag is
 *             partitioned left-biased across the children (clips.rs:65-67)
 *
 * In the TS model `IN` and `OUT` both have `incomingClipId === null`; placement
 * distinguishes an entrance from an exit.
 */

function clip(id: string, trackId: string, from: number, to: number): Clip {
  return {
    id,
    type: "video",
    trackId,
    name: id,
    display: { from, to },
    trim: { from: 0, to: to - from },
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
      flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: {},
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  };
}

function transition(
  id: string,
  outgoingClipId: string,
  incomingClipId: string | null,
  placement: "IN" | "OUT" | "BETWEEN",
): Transition {
  return {
    id,
    kind: "crossfade",
    outgoingClipId,
    incomingClipId,
    placement,
    durationMs: 100,
    alignment: "center",
    easing: "linear",
    params: {},
    reverse: false,
    handles: { leftAvailableMs: 0, rightAvailableMs: 0, warning: false },
  };
}

function track(property: string, times: number[]): KeyframeTrack {
  return {
    property,
    keyframes: times.map((time, i) => ({ id: `${property}-${i}`, time, value: i, interpolation: "linear" })),
    defaultValue: 0,
  };
}

function seed(clips: Clip[], transitions: Transition[] = [], kf: Record<string, Record<string, KeyframeTrack>> = {}) {
  const t = createTrack("video");
  const store = new EngineStoreClass();
  store.dispatch(addTrack(t));
  for (const c of clips) {
    store.dispatch(addClip({ ...c, trackId: t.id }, t.id));
  }
  return new EngineStoreClass({
    ...store.getState(),
    transitions: Object.fromEntries(transitions.map((tr) => [tr.id, tr])),
    keyframesByClip: kf,
  });
}

test("F6 SPLIT: an OUT transition follows the right piece", () => {
  const c = clip("c1", "t", 0, 1000);
  const store = seed([c], [transition("tr1", "c1", null, "OUT")]);

  store.dispatch(splitClip("c1", 500));

  const pieces = Object.values(store.getState().clips).sort((a, b) => a.display.from - b.display.from);
  assert.equal(pieces.length, 2, "clip split into two pieces");
  const right = pieces[1];
  assert.equal(
    store.getState().transitions.tr1.outgoingClipId,
    right.id,
    "the exit boundary now belongs to the right piece",
  );
});

test("F6 SPLIT: an IN transition follows the left piece", () => {
  const c = clip("c1", "t", 0, 1000);
  const store = seed([c], [transition("tr1", "c1", null, "IN")]);

  store.dispatch(splitClip("c1", 500));

  const pieces = Object.values(store.getState().clips).sort((a, b) => a.display.from - b.display.from);
  const left = pieces[0];
  assert.equal(
    store.getState().transitions.tr1.outgoingClipId,
    left.id,
    "the entrance boundary now belongs to the left piece",
  );
});

test("F6 MERGE: outer transitions move to the compound, the internal cut is dropped", () => {
  const a = clip("a", "t", 0, 500);
  const b = clip("b", "t", 500, 1000);
  const store = seed(
    [a, b],
    [
      transition("in-a", "a", null, "IN"),
      transition("cut", "a", "b", "BETWEEN"),
      transition("out-b", "b", null, "OUT"),
    ],
  );

  store.dispatch(mergeClips(["a", "b"]));

  const merged = Object.values(store.getState().clips).find((c) => c.isMerged);
  assert.ok(merged, "a compound clip exists");
  const tr = store.getState().transitions;
  assert.equal(tr["in-a"].outgoingClipId, merged.id, "compound inherits the entrance");
  assert.equal(tr["out-b"].outgoingClipId, merged.id, "compound inherits the exit");
  assert.equal(tr["cut"], undefined, "the internal cut's transition is lost");
});

test("F6 MERGE: both keyframe bags fold into the compound with the second shifted", () => {
  const a = clip("a", "t", 0, 500);
  const b = clip("b", "t", 500, 1000);
  const store = seed([a, b], [], {
    a: { opacity: track("opacity", [100]) },
    b: { opacity: track("opacity", [0]) },
  });

  store.dispatch(mergeClips(["a", "b"]));

  const merged = Object.values(store.getState().clips).find((c) => c.isMerged)!;
  const bag = store.getState().keyframesByClip[merged.id];
  assert.ok(bag, "the compound clip carries a keyframe bag");
  assert.deepEqual(
    bag.opacity.keyframes.map((k) => k.time),
    [100, 500],
    "b's key at local 0 shifts to 500 (second.from - first.from)",
  );
  assert.equal(store.getState().keyframesByClip.a, undefined, "first bag removed");
  assert.equal(store.getState().keyframesByClip.b, undefined, "second bag removed");
});

test("F6 UNMERGE: the compound bag is partitioned back to the children", () => {
  const a = clip("a", "t", 0, 500);
  const b = clip("b", "t", 500, 1000);
  const store = seed([a, b], [], {
    a: { opacity: track("opacity", [100]) },
    b: { opacity: track("opacity", [250]) },
  });
  store.dispatch(mergeClips(["a", "b"]));
  const merged = Object.values(store.getState().clips).find((c) => c.isMerged)!;

  store.dispatch(unmergeClip(merged.id));

  const kf = store.getState().keyframesByClip;
  assert.equal(kf[merged.id], undefined, "compound bag removed");
  assert.deepEqual(kf.a.opacity.keyframes.map((k) => k.time), [100], "first child keeps its key");
  assert.deepEqual(kf.b.opacity.keyframes.map((k) => k.time), [250], "second child's key is rebased");
});

test("F6 UNMERGE: a keyframe exactly on a boundary lands in the earlier child", () => {
  const a = clip("a", "t", 0, 500);
  const b = clip("b", "t", 500, 1000);
  // b-local 0 becomes compound-local 500 — exactly the a/b boundary.
  const store = seed([a, b], [], {
    b: { opacity: track("opacity", [0]) },
  });
  store.dispatch(mergeClips(["a", "b"]));
  const merged = Object.values(store.getState().clips).find((c) => c.isMerged)!;

  store.dispatch(unmergeClip(merged.id));

  const kf = store.getState().keyframesByClip;
  // Left-biased (`partition_keyframe_values_multi`): the key stays at absolute
  // 500, which is child a's end rather than child b's start.
  assert.deepEqual(kf.a.opacity.keyframes.map((k) => k.time), [500], "boundary key goes left");
  assert.equal(kf.b, undefined, "b receives no bag");
});

test("F6 UNMERGE: outer transitions return to the first and last child", () => {
  const a = clip("a", "t", 0, 500);
  const b = clip("b", "t", 500, 1000);
  const store = seed([a, b], [
    transition("in-a", "a", null, "IN"),
    transition("out-b", "b", null, "OUT"),
  ]);
  store.dispatch(mergeClips(["a", "b"]));
  const merged = Object.values(store.getState().clips).find((c) => c.isMerged)!;

  store.dispatch(unmergeClip(merged.id));

  const tr = store.getState().transitions;
  assert.equal(tr["in-a"].outgoingClipId, "a", "entrance returns to the first child");
  assert.equal(tr["out-b"].outgoingClipId, "b", "exit returns to the last child");
});
