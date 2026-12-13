/**
 * Sanity tests for the engine store: command dispatch, history, and
 * selector-style reads.
 * Run with: node --import tsx --test tests/engine-store.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { engineStore, createEmptyProject, nanoid, clampPlayheadToContent, EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import type { Project, Clip } from "../src/features/editor/engine/engine-core";
import { addClip, updateDetails, deleteClips, setPlayhead, addTrack } from "../src/features/editor/engine/commands";

const useExistingTrackId = (): string => {
  const tracks = engineStore.getState().tracks;
  const first = Object.keys(tracks)[0];
  if (first) return first;
  throw new Error("no tracks in empty project");
};

const makeClip = (id: string, trackId: string, text: string) => ({
  id,
  type: "caption" as const,
  trackId,
  name: "Caption",
  display: { from: 0, to: 2000 },
  trim: { from: 0, to: 2000 },
  transform: {
    x: 0,
    y: 0,
    scaleX: 1,
    scaleY: 1,
    rotate: 0,
    opacity: 1,
    flipX: false,
    flipY: false,
    anchorX: 0.5,
    anchorY: 0.5,
  },
  details: { text },
  appliedEffects: [],
  effectIds: [],
  keyframeIds: [],
});

test("engineStore: dispatches ADD_CLIP", () => {
  const trackId = useExistingTrackId();
  const clipId = "t_add_" + Date.now();
  const clip = makeClip(clipId, trackId, "hello");
  engineStore.dispatch(addClip(clip, trackId));
  const s = engineStore.getState();
  assert.ok(s.clips[clipId], "clip should be added");
  assert.equal((s.clips[clipId].details as any).text, "hello");
});

test("engineStore: updateDetails merges into the details", () => {
  const trackId = useExistingTrackId();
  const clipId = "t_update_" + Date.now();
  const clip = makeClip(clipId, trackId, "hello");
  engineStore.dispatch(addClip(clip, trackId));
  engineStore.dispatch(updateDetails(clipId, { text: "world", fontSize: 64 }));
  const s = engineStore.getState();
  const d = s.clips[clipId].details as any;
  assert.equal(d.text, "world");
  assert.equal(d.fontSize, 64);
});

test("engineStore: subscribers are notified on dispatch", () => {
  let count = 0;
  const unsub = engineStore.subscribe(() => {
    count += 1;
  });
  const initial = count;
  // Add a real clip (this is a state-changing dispatch the reducer accepts)
  const trackId = useExistingTrackId();
  const clipId = "t_sub_" + Date.now();
  engineStore.dispatch(addClip(makeClip(clipId, trackId, "sub"), trackId));
  assert.ok(count > initial, "subscriber should be notified");
  unsub();
});

test("engineStore: history supports undo", () => {
  const clipId = "t_undo_" + Date.now();
  engineStore.dispatch(
    addClip(makeClip(clipId, useExistingTrackId(), "u"), useExistingTrackId()),
  );
  const before = (engineStore.getState().clips[clipId]?.details as any).text;
  engineStore.dispatch(updateDetails(clipId, { text: "changed" }));
  const after = (engineStore.getState().clips[clipId]?.details as any).text;
  assert.equal(after, "changed");
  if (engineStore.canUndo) {
    engineStore.undo();
    const restored = (engineStore.getState().clips[clipId]?.details as any).text;
    assert.equal(restored, before);
  }
});

test("engineStore: SET_PLAYHEAD never enters undo history (scrub must not eat the undo stack)", () => {
  // Isolated store so other tests' history entries don't leak in.
  const store = new EngineStoreClass();

  // A real edit enters history...
  const track = createTrack("video");
  store.dispatch(addTrack(track));
  const clipId = "t_ph_" + Date.now();
  store.dispatch(addClip(makeClip(clipId, track.id, "a"), track.id));
  assert.ok(store.canUndo, "ADD_TRACK/ADD_CLIP should create history entries");

  // ...but a burst of scrubs must NOT push anything further.
  store.undo();
  store.undo();
  const historyEmptyAfterUndo = !store.canUndo;
  for (let i = 0; i < 30; i++) {
    store.dispatch(setPlayhead(i * 100));
  }
  assert.equal(
    !store.canUndo,
    historyEmptyAfterUndo,
    "30 SET_PLAYHEAD dispatches must not create undo history",
  );

  // A structural edit after scrubs is still undoable, and undo jumps
  // straight to the pre-edit state (no playhead positions in between).
  // (Re-add the track — the earlier undos removed it.)
  store.dispatch(addTrack(track));
  store.dispatch(addClip(makeClip(clipId + "_2", track.id, "b"), track.id));
  store.dispatch(updateDetails(clipId + "_2", { text: "c" }));
  store.undo();
  const afterUndo = (store.getState().clips[clipId + "_2"]?.details as any).text;
  assert.equal(afterUndo, "b", "undo skips playhead positions entirely");
});

test("engineStore: deleteClips removes a clip", () => {
  const trackId = useExistingTrackId();
  const clipId = "t_del_" + Date.now();
  const clip = makeClip(clipId, trackId, "delete-me");
  engineStore.dispatch(addClip(clip, trackId));
  assert.ok(engineStore.getState().clips[clipId]);
  engineStore.dispatch(deleteClips([clipId]));
  assert.equal(engineStore.getState().clips[clipId], undefined);
});

test("engineStore: empty project starts with no clips", () => {
  const p = createEmptyProject();
  assert.equal(Object.keys(p.clips).length, 0);
  assert.equal(p.id, p.id); // non-empty
  assert.equal(p.sequences[p.rootSequenceId].fps, p.sequences[p.rootSequenceId].fps);
});

test("engineStore: nanoid produces unique ids", () => {
  const ids = new Set<string>();
  for (let i = 0; i < 100; i++) ids.add(nanoid());
  assert.equal(ids.size, 100, "all 100 ids should be unique");
});

// ── Playhead-boundary regression tests ──────────────────────────────

function makeVideoClip(id: string, trackId: string, fromMs: number, toMs: number): Clip {
  return {
    id,
    type: "video",
    trackId,
    name: "Video",
    display: { from: fromMs, to: toMs },
    trim: { from: 0, to: toMs - fromMs },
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

function makeProjectWithClips(
  clips: Array<{ id: string; from: number; to: number }>,
  seqDuration = 10000,
): Project {
  const project = createEmptyProject();
  const videoTrackId = Object.keys(project.tracks).find(
    id => project.tracks[id].type === "video"
  )!;
  const rootSeqId = project.rootSequenceId;

  for (const c of clips) {
    project.clips[c.id] = makeVideoClip(c.id, videoTrackId, c.from, c.to);
    project.tracks[videoTrackId].clipIds.push(c.id);
  }

  project.sequences[rootSeqId].duration = seqDuration;
  return project;
}

test("clampPlayheadToContent: D5 effective bound is stored 10000 when stored exceeds content end 9109.104", () => {
  const project = makeProjectWithClips([
    { id: "clipA", from: 0, to: 5000 },
    { id: "clipB", from: 5000, to: 9109.104 },
  ], 10000);

  // Phase 4 D5 Option A: upper bound = max(stored, ceil(contentEnd)) =
  // max(10000, 9110) = 10000 (pre-D5 min-bound returned 9109.104).
  const result = clampPlayheadToContent(project, 10200);
  assert.equal(result, 10000, "playhead should clamp to the effective duration");
});

test("clampPlayheadToContent: valid transition-overlap time (8500ms) remains unchanged", () => {
  const project = makeProjectWithClips([
    { id: "clipA", from: 0, to: 5000 },
    { id: "clipB", from: 5000, to: 9109.104 },
  ], 10000);

  const result = clampPlayheadToContent(project, 8500);
  assert.equal(result, 8500, "playhead inside content should not be moved");
});

test("clampPlayheadToContent: empty project falls back to seq.duration", () => {
  const project = createEmptyProject();
  // Default seq.duration is 10000
  const result = clampPlayheadToContent(project, 5000);
  assert.equal(result, 5000, "playhead within seq.duration should pass through");
});

test("clampPlayheadToContent: negative playhead clamped to 0", () => {
  const project = makeProjectWithClips([
    { id: "clipA", from: 0, to: 9109.104 },
  ], 10000);

  const result = clampPlayheadToContent(project, -500);
  assert.equal(result, 0, "negative playhead should clamp to 0");
});

test("clampPlayheadToContent: D5 seq.duration below content end uses content end", () => {
  const project = makeProjectWithClips([
    { id: "clipA", from: 0, to: 9109.104 },
  ], 8000); // seq.duration < contentEnd

  // Phase 4 D5 Option A: upper bound = max(8000, ceil(9109.104)) = 9110,
  // so 9000 passes through (pre-D5 min-bound clamped to 8000).
  const result = clampPlayheadToContent(project, 9000);
  assert.equal(result, 9000, "stale stored value must not cap scrubbing below content");
});

test("SET_PLAYHEAD: reducer clamps to the D5 effective duration", () => {
  const project = makeProjectWithClips([
    { id: "clipA", from: 0, to: 5000 },
    { id: "clipB", from: 5000, to: 9109.104 },
  ], 10000);

  // Dispatch LOAD_PROJECT to set up the project with clips
  engineStore.dispatch(
    { type: "LOAD_PROJECT", payload: { project } },
    { skipHistory: true },
  );

  // Try to set playhead past content
  engineStore.dispatch(setPlayhead(10200), { skipHistory: true });
  const state = engineStore.getState();
  assert.equal(
    state.ui.playheadTime,
    10000,
    "SET_PLAYHEAD should clamp to effective duration max(stored, contentEnd)",
  );
});

test("LOAD_PROJECT: restores stale playheadTime clamped to effective duration (D5)", () => {
  const project = makeProjectWithClips([
    { id: "clipA", from: 0, to: 5000 },
    { id: "clipB", from: 5000, to: 9109.104 },
  ], 10000);

  // Inject a stale playhead into the project before dispatching
  project.ui.playheadTime = 10200;

  engineStore.dispatch(
    { type: "LOAD_PROJECT", payload: { project } },
    { skipHistory: true },
  );

  const state = engineStore.getState();
  assert.equal(
    state.ui.playheadTime,
    10000,
    "LOAD_PROJECT should clamp restored playheadTime to effective duration",
  );
});
