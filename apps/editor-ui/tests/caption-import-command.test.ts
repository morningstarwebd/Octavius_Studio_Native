import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import { cuesToCaptionImport } from "../src/features/editor/captions/caption-import-adapter";
import { planCaptionImport } from "../src/features/editor/captions/caption-import-command";

const STYLE = { fontSize: 32, fontFamily: "Inter-Bold", fontUrl: "https://example.invalid/inter.woff2" };

function ids(prefix = "id"): () => string {
  let n = 0;
  return () => `${prefix}${++n}`;
}

const SPECS = cuesToCaptionImport([
  { startMs: 500, endMs: 1500, text: "First caption" },
  { startMs: 2000, endMs: 3000, text: "Second caption" },
]);

test("plan: one track command then one ADD_CLIP per caption", () => {
  const plan = planCaptionImport({
    specs: SPECS, style: STYLE, scale: 0.8, sourceName: "subs.srt", format: "srt", makeId: ids(),
  });

  assert.equal(plan.commands[0].type, "ADD_TRACK");
  assert.deepEqual(plan.commands.slice(1).map((c) => c.type), ["ADD_CLIP", "ADD_CLIP"]);
  assert.equal(plan.clipIds.length, 2);
  assert.ok(plan.trackId);
});

test("plan: the batch applies to the store as one undoable import", () => {
  const store = new EngineStoreClass();
  const plan = planCaptionImport({
    specs: SPECS, style: STYLE, scale: 0.8, sourceName: "subs.srt", format: "srt", makeId: ids(),
  });

  store.beginBatch();
  for (const command of plan.commands) store.dispatch(command);
  store.endBatch("Import captions");

  const state = store.getState();
  const track = state.tracks[plan.trackId!];
  assert.ok(track);
  assert.equal(track.group, "subtitle");
  assert.equal(track.clipIds.length, 2);

  const first = state.clips[plan.clipIds[0]];
  assert.equal(first.display.from, 500);
  assert.equal(first.display.to, 1500);
  assert.equal(first.details.text, "First caption");
  assert.equal(first.details.wordTimingSource, "synthetic");
  assert.deepEqual(
    (first.details.words as { word: string }[]).map((w) => w.word),
    ["First", "caption"],
  );
  assert.deepEqual(first.metadata?.importedCaptionFile, { format: "srt" });
  assert.equal(first.metadata?.sourceUrl, "subs.srt");

  store.undo();
  assert.equal(store.getState().clips[plan.clipIds[0]], undefined, "one undo must revert the whole import");
  assert.equal(store.getState().tracks[plan.trackId!], undefined, "the imported track is part of the same batch");

  store.redo();
  assert.ok(store.getState().clips[plan.clipIds[0]], "redo restores the imported clips");
  assert.equal(store.getState().clips[plan.clipIds[1]].display.from, 2000);
  assert.deepEqual(
    (store.getState().clips[plan.clipIds[0]].details.words as { word: string }[]).map((w) => w.word),
    ["First", "caption"],
    "word data survives undo/redo",
  );
});

test("plan: an existing subtitle track is reused, not duplicated", () => {
  const store = new EngineStoreClass();
  const track = createTrack("caption", { name: "S1", order: 0 });
  store.dispatch({ type: "ADD_TRACK", payload: { track } } as never);

  const plan = planCaptionImport({
    specs: SPECS, existingTrack: track, style: STYLE, scale: 0.8, sourceName: "subs.vtt", format: "vtt", makeId: ids(),
  });

  assert.deepEqual(plan.commands.map((c) => c.type), ["ADD_CLIP", "ADD_CLIP"]);
  assert.equal(plan.trackId, track.id);
});

test("plan: empty specs plan nothing and create no track", () => {
  const plan = planCaptionImport({
    specs: [], style: STYLE, scale: 0.8, sourceName: "empty.srt", format: "srt", makeId: ids(),
  });
  assert.deepEqual(plan, { commands: [], clipIds: [], trackId: null });
});
