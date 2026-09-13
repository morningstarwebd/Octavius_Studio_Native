/**
 * Tests for the Editor Semantic Resolver (ai/tools/semantic-resolve.ts).
 * Verifies the fixed ladder: Exact ID -> Exact name -> Semantic/positional ->
 * Unique fuzzy -> Multiple -> ASK -> No match -> FAIL.
 * Run with: node --import tsx --test tests/ai-semantic-resolve.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { engineStore, type Clip, type Track, type UploadedFile } from "../src/features/editor/engine/engine-core";
import { resolveClipRef, resolveClipSet, resolveUploadSet, parseTimeMs } from "../src/features/editor/ai/tools/semantic-resolve";

function setEngineState(partial: Record<string, unknown>) {
  (engineStore as unknown as { state: Record<string, unknown> }).state = {
    clips: {},
    uploads: [],
    folders: [],
    tracks: {},
    sequences: {},
    transitions: {},
    ui: { selection: [], playheadTime: 0 },
    ...partial,
  };
}

function clip(id: string, name: string, trackId: string, from: number, to: number, type: Clip["type"] = "video"): Clip {
  return {
    id,
    name,
    type,
    trackId,
    display: { from, to },
    trim: { from: 0, to: to - from },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: {},
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  } as Clip;
}

function videoTrack(id: string, name: string, order: number, clipIds: string[]): Track {
  return { id, type: "video", group: "video", name, order, clipIds } as Track;
}

function audioTrack(id: string, name: string, order: number, clipIds: string[]): Track {
  return { id, type: "audio", group: "audio", name, order, clipIds } as Track;
}

function baseState() {
  return {
    clips: {
      c1: clip("c1", "Interview", "tV1", 0, 10000),
      c2: clip("c2", "Broll", "tV1", 10000, 20000),
      c3: clip("c3", "Interview Audio", "tA1", 0, 10000, "audio"),
    },
    tracks: {
      tV1: videoTrack("tV1", "V1", 0, ["c1", "c2"]),
      tA1: audioTrack("tA1", "A1", 1, ["c3"]),
    },
  };
}

test("ladder 1: exact id", () => {
  setEngineState(baseState());
  const r = resolveClipRef("c2");
  assert.equal(r.status, "exact-id");
  assert.equal(r.match?.id, "c2");
});

test("ladder 2: exact name", () => {
  setEngineState(baseState());
  const r = resolveClipRef("Interview");
  assert.equal(r.status, "exact-name");
  assert.equal(r.match?.id, "c1");
});

test("ladder 3: semantic 'last clip'", () => {
  setEngineState(baseState());
  const r = resolveClipRef("last clip");
  assert.equal(r.status, "semantic");
  assert.equal(r.kind, "last");
  assert.equal(r.match?.id, "c2");
});

test("ladder 3: semantic 'first clip'", () => {
  setEngineState(baseState());
  const r = resolveClipRef("first clip");
  assert.equal(r.kind, "first");
  assert.equal(r.match?.id, "c1");
});

test("ladder 3: semantic selected clip", () => {
  setEngineState({ ...baseState(), ui: { selection: ["c1"], playheadTime: 0 } });
  const r = resolveClipRef("selected clip");
  assert.equal(r.kind, "selection");
  assert.equal(r.match?.id, "c1");
});

test("ladder 3: semantic under playhead", () => {
  setEngineState({ ...baseState(), ui: { selection: [], playheadTime: 15000 } });
  const r = resolveClipRef("the clip under the playhead");
  assert.equal(r.kind, "playhead");
  assert.equal(r.match?.id, "c2");
});

test("ladder 3: semantic at time", () => {
  setEngineState(baseState());
  const r = resolveClipRef("clip at 15s");
  assert.equal(r.kind, "at-time");
  assert.equal(r.match?.id, "c2");
});

test("ladder 3: semantic 'last clip on V1' (track scope)", () => {
  setEngineState(baseState());
  const r = resolveClipRef("last clip on V1");
  assert.equal(r.kind, "last");
  assert.equal(r.match?.id, "c2");
});

test("ladder 3: semantic 'clip after interview' resolves adjacent, never guesses", () => {
  setEngineState(baseState());
  const r = resolveClipRef("the clip after interview");
  assert.equal(r.kind, "after");
  assert.equal(r.match?.id, "c2");
});

test("ladder 4: unique fuzzy match", () => {
  setEngineState(baseState());
  const r = resolveClipRef("rol");
  assert.equal(r.status, "unique");
  assert.equal(r.match?.id, "c2");
});

test("ladder 5: multiple fuzzy matches -> ASK (candidates, no match)", () => {
  setEngineState(baseState());
  const r = resolveClipRef("inter");
  assert.equal(r.status, "ambiguous");
  assert.equal(r.match, null);
  assert.equal(r.candidates.length, 2);
});

test("ladder 6: no match -> FAIL", () => {
  setEngineState(baseState());
  const r = resolveClipRef("zzz-nonexistent");
  assert.equal(r.status, "none");
  assert.equal(r.match, null);
});

test("track scope with multiple clips -> ASK", () => {
  setEngineState(baseState());
  const r = resolveClipRef("the clip on V1");
  assert.equal(r.status, "ambiguous");
  assert.equal(r.candidates.length, 2);
});

test("parseTimeMs handles formats", () => {
  assert.equal(parseTimeMs("1:30"), 90000);
  assert.equal(parseTimeMs("00:32"), 32000);
  assert.equal(parseTimeMs("32s"), 32000);
  assert.equal(parseTimeMs("90000ms"), 90000);
});

test("resolveClipSet: all clips after playhead", () => {
  setEngineState({ ...baseState(), ui: { selection: [], playheadTime: 5000 } });
  const r = resolveClipSet("all clips after the playhead");
  assert.equal(r.status, "set");
  assert.equal(r.clips.length, 1);
  assert.equal(r.clips[0].id, "c2");
});

test("resolveClipSet: all clips on V1", () => {
  setEngineState(baseState());
  const r = resolveClipSet("all clips on V1");
  assert.equal(r.status, "set");
  assert.equal(r.clips.length, 2);
});

test("resolveClipSet returns none for a single-name reference", () => {
  setEngineState(baseState());
  const r = resolveClipSet("interview");
  assert.equal(r.status, "none");
});

test("resolveUploadSet: all mp4 files", () => {
  const uploads: UploadedFile[] = [
    { id: "u1", fileName: "a.mp4", contentType: "video/mp4" },
    { id: "u2", fileName: "b.mp4", contentType: "video/mp4" },
    { id: "u3", fileName: "c.png", contentType: "image/png" },
  ] as UploadedFile[];
  setEngineState({ ...baseState(), uploads });
  const r = resolveUploadSet("all mp4 files");
  assert.equal(r.status, "set");
  assert.equal(r.uploads.length, 2);
});
