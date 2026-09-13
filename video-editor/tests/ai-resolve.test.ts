/**
 * Tests for the strict object resolver used by every agent tool.
 * Verifies the ambiguity ladder: exact id -> exact name -> unique fuzzy ->
 * ambiguous (candidates) -> none.
 * Run with: node --import tsx --test tests/ai-resolve.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { engineStore, type Clip, type UploadedFile, type ProjectFolder } from "../src/features/editor/engine/engine-core";
import { resolveClipStrict, resolveUploadStrict, resolveFolderStrict, resolutionError } from "../src/features/editor/ai/tools/resolve";

function setEngineState(partial: Record<string, unknown>) {
  (engineStore as unknown as { state: Record<string, unknown> }).state = {
    clips: {},
    uploads: [],
    folders: [],
    tracks: {},
    ui: { selection: [] },
    ...partial,
  };
}

function clip(id: string, name: string): Clip {
  return {
    id,
    name,
    type: "video",
    trackId: "t1",
    display: { from: 0, to: 1000 },
    trim: { from: 0, to: 1000 },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: {},
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  } as Clip;
}

function upload(id: string, fileName: string, extra: Partial<UploadedFile> = {}): UploadedFile {
  return {
    id,
    fileName,
    filePath: "",
    fileSize: 1,
    contentType: "video/mp4",
    type: "video",
    status: "completed",
    progress: 100,
    createdAt: 0,
    ...extra,
  } as UploadedFile;
}

function folder(id: string, name: string): ProjectFolder {
  return { id, name, createdAt: 0 } as ProjectFolder;
}

test("resolveClipStrict: exact id match", () => {
  setEngineState({ clips: { a: clip("a", "interview.mp4") } });
  const r = resolveClipStrict("a");
  assert.equal(r.status, "exact-id");
  assert.equal(r.match?.id, "a");
});

test("resolveClipStrict: exact name match (case-insensitive)", () => {
  setEngineState({ clips: { a: clip("a", "Interview.mp4") } });
  const r = resolveClipStrict("interview.mp4");
  assert.equal(r.status, "exact-name");
  assert.equal(r.match?.id, "a");
});

test("resolveClipStrict: unique fuzzy match", () => {
  setEngineState({ clips: { a: clip("a", "vacation-beach.mp4") } });
  const r = resolveClipStrict("beach");
  assert.equal(r.status, "unique");
  assert.equal(r.match?.id, "a");
});

test("resolveClipStrict: ambiguous -> candidates, never a match", () => {
  setEngineState({
    clips: {
      a: clip("a", "interview.mp4"),
      b: clip("b", "interview_final.mp4"),
      c: clip("c", "interview_final_v2.mp4"),
    },
  });
  const r = resolveClipStrict("interview");
  assert.equal(r.status, "ambiguous");
  assert.equal(r.match, null);
  assert.equal(r.candidates.length, 3);
});

test("resolveClipStrict: none", () => {
  setEngineState({ clips: { a: clip("a", "intro.mp4") } });
  const r = resolveClipStrict("nonexistent");
  assert.equal(r.status, "none");
  assert.equal(r.match, null);
});

test("resolveUploadStrict: ambiguous by fileName", () => {
  setEngineState({
    uploads: [
      upload("u1", "interview.mp4"),
      upload("u2", "interview_final.mp4"),
    ],
  });
  const r = resolveUploadStrict("interview");
  assert.equal(r.status, "ambiguous");
  assert.equal(r.candidates.length, 2);
});

test("resolveFolderStrict: exact name", () => {
  setEngineState({ folders: [folder("f1", "Videos")] });
  const r = resolveFolderStrict("videos");
  assert.equal(r.status, "exact-name");
  assert.equal(r.match?.id, "f1");
});

test("resolutionError surfaces candidates for ambiguous", () => {
  setEngineState({
    clips: {
      a: clip("a", "interview.mp4"),
      b: clip("b", "interview_final.mp4"),
    },
  });
  const r = resolveClipStrict("interview");
  const err = resolutionError(r, "clips");
  assert.equal(err.ok, false);
  assert.ok(Array.isArray(err.matches));
  assert.equal(err.matches?.length, 2);
});
