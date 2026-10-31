/**
 * tests/native-keyframe-track-batch.test.ts
 *
 * The atomic multi-channel keyframe commands (`SET_KEYFRAME_TRACKS` /
 * `REMOVE_KEYFRAME_TRACKS`) and the Rust parity rules they must keep.
 *
 * WHY THIS EXISTS
 * ---------------
 * A mask tracking run produces the six affine channels `a/b/c/d/tx/ty` for one
 * gesture. Written channel-by-channel, each write was its own native history
 * entry, so undoing a tracked run took six presses — and after the FIRST press
 * the evaluator sampled a half-rewound affine (e.g. a/d restored, tx/ty still
 * tracked), which is a visibly wrong mask rather than an inconvenient one.
 *
 * The commands are the structural fix: six channels in, ONE dispatch, ONE
 * history entry. These tests pin that one dispatch carries the whole set and
 * that the no-op rules match `octavius-core`'s reducer (an empty or malformed
 * batch must change nothing, so it cannot burn an undo slot).
 *
 * RUN: node --import tsx --test tests/native-keyframe-track-batch.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { reducer as reduce } from "../src/features/editor/engine/engine-core/reducer";
import type { EditorCommand } from "../src/features/editor/engine/engine-core/commands";
import type { Project } from "../src/features/editor/engine/engine-core/types";
import {
  setKeyframeTracks,
  removeKeyframeTracks,
} from "../src/features/editor/engine/commands";

const HERE = dirname(fileURLToPath(import.meta.url));
const TRACKING_SRC = join(
  HERE,
  "../src/features/editor/control-item/common/mask-tracking-actions.ts",
);

const MASK_CHANNELS = ["a", "b", "c", "d", "tx", "ty"] as const;

function track(value: number) {
  return {
    property: "unused",
    keyframes: [{ id: "k", time: 0, value, interpolation: "linear" as const }],
    defaultValue: 0,
    valueTypeName: "number" as const,
  };
}

/** Six affine channels keyed the way `maskTrackProperty` keys them. */
function affineTracks(seed = 0): Record<string, ReturnType<typeof track>> {
  const tracks: Record<string, ReturnType<typeof track>> = {};
  MASK_CHANNELS.forEach((channel, i) => {
    tracks[`mask.m1.${channel}`] = track(seed + i);
  });
  return tracks;
}

function projectWith(
  keyframesByClip: Record<string, Record<string, ReturnType<typeof track>>>,
): Project {
  return { keyframesByClip } as unknown as Project;
}

test("one command writes every channel of the run", () => {
  const state = projectWith({ c1: {} });
  const next = reduce(
    state,
    setKeyframeTracks("c1", affineTracks(0)) as unknown as EditorCommand,
  );
  for (const [i, channel] of MASK_CHANNELS.entries()) {
    const written = next.keyframesByClip.c1?.[`mask.m1.${channel}`];
    assert.ok(written, `mask.m1.${channel} must land in the same state change`);
    assert.equal(written.keyframes[0].value, i);
  }
});

test("a batch merges into the clip without touching other properties", () => {
  let state = projectWith({ c1: { opacity: track(0.25) } });
  state = reduce(
    state,
    setKeyframeTracks("c1", affineTracks(1)) as unknown as EditorCommand,
  );
  assert.equal(state.keyframesByClip.c1.opacity.keyframes[0].time, 0);
  assert.equal(state.keyframesByClip.c1.opacity.keyframes[0].value, 0.25);
  assert.equal(state.keyframesByClip.c1["mask.m1.ty"].keyframes[0].value, 6);
});

test("an empty batch is a no-op, not a history entry", () => {
  const state = projectWith({ c1: { "mask.m1.tx": track(999) } });
  for (const tracks of [{}, undefined]) {
    const next = reduce(
      state,
      {
        type: "SET_KEYFRAME_TRACKS",
        payload: { clipId: "c1", tracks: tracks as never },
      } as unknown as EditorCommand,
    );
    assert.equal(next, state, "a rejected batch must return the same state");
  }
});

test("removing a mask drops every channel in one step", () => {
  let state = projectWith({ c1: { opacity: track(0.5), ...affineTracks(0) } });
  state = reduce(
    state,
    removeKeyframeTracks(
      "c1",
      MASK_CHANNELS.map((channel) => `mask.m1.${channel}`),
    ) as unknown as EditorCommand,
  );
  const left = Object.keys(state.keyframesByClip.c1);
  assert.deepEqual(left, ["opacity"], "no orphan mask channel may survive");
});

test("a removal covering no channel reports no change", () => {
  const state = projectWith({ c1: { opacity: track(0.5) } });
  assert.equal(
    reduce(
      state,
      removeKeyframeTracks("c1", ["mask.m1.tx"]) as unknown as EditorCommand,
    ),
    state,
  );
  assert.equal(
    reduce(
      state,
      removeKeyframeTracks("missing-clip", ["opacity"]) as unknown as EditorCommand,
    ),
    state,
  );
});

test("the tracking run issues the write once, not once per channel", () => {
  // The call-site guarantee behind the single history entry: if the run ever
  // goes back to a channel-per-dispatch loop the native store gets six entries
  // and one undo press leaves a half-rewound affine.
  const src = readFileSync(TRACKING_SRC, "utf8");
  assert.match(
    src,
    /dispatchEditorCommand\(setKeyframeTracks\(clipId, tracks\)\)/,
    "writeMaskAffineTracks must issue one atomic track batch",
  );
  assert.doesNotMatch(
    src,
    /dispatchEditorCommand\(setKeyframeTrack\(/,
    "per-channel writes would each cost their own undo entry",
  );
  assert.match(
    src,
    /dispatchEditorCommand\(removeKeyframeTracks\(clipId, properties\)\)/,
    "removeMaskTracks must issue one atomic removal",
  );
});

test("both languages name the same wire contract", () => {
  const set = setKeyframeTracks("clip-1", affineTracks(0));
  assert.equal(set.type, "SET_KEYFRAME_TRACKS");
  assert.deepEqual(Object.keys(set.payload), ["clipId", "tracks"]);
  assert.equal(set.payload.clipId, "clip-1");
  assert.equal(
    set.payload.tracks["mask.m1.a"].keyframes[0].value,
    0,
    "camelCase payload keys must match serde's camelCase rename",
  );

  const remove = removeKeyframeTracks("clip-1", ["mask.m1.a"]);
  assert.equal(remove.type, "REMOVE_KEYFRAME_TRACKS");
  assert.deepEqual(remove.payload.properties, ["mask.m1.a"]);
});
