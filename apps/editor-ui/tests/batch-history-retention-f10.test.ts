import assert from "node:assert/strict";
import { test } from "node:test";
import { EngineStoreClass, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip } from "../src/features/editor/engine/engine-core";
import { addClip, addTrack, updateClipProperties } from "../src/features/editor/engine/commands";

/**
 * F10 — memory aspect of the batch history fallback.
 *
 * The audit claimed `endBatch` "retains a second full project object per batch
 * entry, doubling memory alongside `before`" (audit §F10, store.ts endBatch).
 *
 * These tests measure the actual retention shape instead of assuming it.
 * They are structural object-retention tests, NOT heap profiles.
 */

interface SnapshotEntry {
  before: unknown;
  after?: unknown;
  command: { type: string; payload?: { project?: unknown } };
}
type HistoryProbe = { past: SnapshotEntry[]; future: SnapshotEntry[] };

const probe = (store: EngineStoreClass): HistoryProbe =>
  store as unknown as HistoryProbe;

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
  return { store, clip, track };
}

test("F10: the batch fallback's LOAD_PROJECT payload aliases `after` (no second project copy)", () => {
  const { store, clip } = seeded();
  store.beginBatch();
  store.dispatch(updateClipProperties(clip.id, { name: "renamed" }));
  store.endBatch("rename");

  const entry = probe(store).past.at(-1);
  assert.ok(entry, "a batch entry exists");
  assert.equal(entry.command.type, "LOAD_PROJECT", "snapshot fallback path is taken");
  assert.ok(entry.after, "F2 recorded the result");

  // The claimed "second full project object" is the SAME object as `after`.
  assert.equal(
    entry.command.payload?.project,
    entry.after,
    "payload.project must alias `after`, so the entry retains 2 distinct projects (before+after), not 3",
  );
});

test("F10: a batch entry retains exactly two distinct project objects", () => {
  const { store, clip } = seeded();
  store.beginBatch();
  store.dispatch(updateClipProperties(clip.id, { name: "renamed" }));
  store.endBatch("rename");

  const entry = probe(store).past.at(-1)!;
  const distinct = new Set<unknown>([entry.before, entry.after, entry.command.payload?.project]);
  assert.equal(
    distinct.size,
    2,
    `expected {before, after} = 2 distinct projects, got ${distinct.size}`,
  );
});

test("F10: adjacent batch entries share snapshots rather than duplicating them", () => {
  const { store, clip } = seeded();

  store.beginBatch();
  store.dispatch(updateClipProperties(clip.id, { name: "first" }));
  store.endBatch("one");

  store.beginBatch();
  store.dispatch(updateClipProperties(clip.id, { name: "second" }));
  store.endBatch("two");

  const past = probe(store).past;
  const older = past.at(-2)!;
  const newer = past.at(-1)!;

  // The newer entry's `before` is the older entry's `after`: one object, two
  // references. Retention therefore scales with distinct project versions,
  // not with 2x the entry count.
  assert.equal(
    newer.before,
    older.after,
    "consecutive batch entries must share the intermediate project object",
  );
});

test("F10: new history drops the redo stack and the depth stays bounded", () => {
  const { store, clip } = seeded();

  store.beginBatch();
  store.dispatch(updateClipProperties(clip.id, { name: "a" }));
  store.endBatch("a");
  store.undo();
  assert.equal(probe(store).future.length, 1, "undo populates the redo stack");

  store.beginBatch();
  store.dispatch(updateClipProperties(clip.id, { name: "b" }));
  store.endBatch("b");
  assert.equal(
    probe(store).future.length,
    0,
    "a new entry must invalidate the redo stack (no unreachable snapshots kept)",
  );

  for (let i = 0; i < 40; i++) {
    store.beginBatch();
    store.dispatch(updateClipProperties(clip.id, { name: `n${i}` }));
    store.endBatch(`n${i}`);
  }
  const depth = probe(store).past.length;
  assert.ok(depth <= 10, `history depth must stay bounded by MAX_HISTORY (got ${depth})`);
});
