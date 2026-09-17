/**
 * Tests for the new editor-capability-parity tools (P1–P9): transport, tracks,
 * captions, view, clip-ops, project-ops, transitions, effects.
 * Run with: node --import tsx --test tests/ai-new-tools.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { engineStore, type Clip, type Track } from "../src/features/editor/engine/engine-core";
import { buildEditorTools } from "../src/features/editor/ai/tools/registry";
import { APPROVAL_REQUIRED_TOOLS } from "../src/features/editor/ai/tools/approval-policy";
import { VIDEO_TRANSITIONS, isTransitionDisabled } from "../src/features/editor/data/video-transitions";
import { setExportRunner } from "../src/features/editor/ai/export-bridge";

function setEngineState(partial: Record<string, unknown>) {
  (engineStore as unknown as { state: Record<string, unknown> }).state = {
    clips: {},
    uploads: [],
    folders: [],
    tracks: {},
    sequences: { root: { id: "root", fps: 30, trackOrder: [], durationMs: 0, tracks: {}, trackIds: [] } },
    rootSequenceId: "root",
    transitions: {},
    timelineMarkers: [],
    keyframesByClip: {},
    ui: { selection: [], playheadTime: 0 },
    ...partial,
  };
}

function clip(id: string, name: string, trackId: string, from: number, to: number): Clip {
  return {
    id,
    name,
    type: "video",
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

function track(id: string, type: string, name: string, order: number): Track {
  return { id, type, group: type === "audio" ? "audio" : type === "caption" ? "subtitle" : type === "text" ? "text" : type === "video" ? "video" : "overlay", name, order, clipIds: [], volume: 1 } as unknown as Track;
}

const tools = buildEditorTools();

test("play/pause/stop drive playback state", async () => {
  setEngineState({});
  assert.equal((await tools.play.execute({}, {}) as any).ok, true);
  assert.equal(engineStore.getState().ui?.isPlaying, true);
  assert.equal((await tools.pause.execute({}, {}) as any).ok, true);
  assert.equal(engineStore.getState().ui?.isPlaying, false);
  assert.equal((await tools.stop.execute({}, {}) as any).ok, true);
  assert.equal(engineStore.getState().ui?.playheadTime, 0);
});

test("loop sets mark in/out", async () => {
  setEngineState({});
  const r = (await tools.loop.execute({ markInMs: 1000, markOutMs: 5000 }, {})) as any;
  assert.equal(r.ok, true);
  assert.equal(engineStore.getState().ui?.markIn, 1000);
  assert.equal(engineStore.getState().ui?.markOut, 5000);
});

test("step_frame moves the playhead by frames", async () => {
  setEngineState({ ui: { selection: [], playheadTime: 0 } });
  const r = (await tools.step_frame.execute({ direction: 1, frames: 2 }, {})) as any;
  assert.equal(r.ok, true);
  // fps 30 -> 2 frames = 66.67ms
  assert.ok(Math.abs((engineStore.getState().ui?.playheadTime ?? 0) - 1000 / 30 * 2) < 0.5);
});

test("set_zoom accepts fit and numeric", async () => {
  setEngineState({});
  assert.equal((await tools.set_zoom.execute({ fit: true }, {}) as any).ok, true);
  assert.equal((await tools.set_zoom.execute({ zoom: 2 }, {}) as any).ok, true);
  assert.equal(engineStore.getState().ui?.zoom, 2);
});

test("add_track / delete_track / reorder_track", async () => {
  setEngineState({ tracks: { tV1: track("tV1", "video", "V1", 0) } });
  const added = (await tools.add_track.execute({ type: "video" }, {})) as any;
  assert.equal(added.ok, true);
  assert.ok(engineStore.getState().tracks[added.trackId]);
  const reordered = (await tools.reorder_track.execute({ trackId: added.trackId, toIndex: 0 }, {})) as any;
  assert.equal(reordered.ok, true);
  const del = (await tools.delete_track.execute({ trackId: added.trackId }, {})) as any;
  assert.equal(del.ok, true);
  assert.equal(engineStore.getState().tracks[added.trackId], undefined);
});

test("add_caption auto-creates subtitle track and stores text", async () => {
  setEngineState({ tracks: {} });
  const r = (await tools.add_caption.execute({ text: "Hello world", startMs: 1000, durationMs: 2000 }, {})) as any;
  assert.equal(r.ok, true);
  const c = engineStore.getState().clips[r.clipId];
  assert.equal(c.type, "caption");
  assert.equal(c.details?.text, "Hello world");
  assert.equal(engineStore.getState().tracks[c.trackId]?.type, "caption");
});

test("update_caption merges styling without clobbering text", async () => {
  setEngineState({
    tracks: { tS1: track("tS1", "caption", "S1", 0) },
    clips: { cap1: { ...clip("cap1", "cap", "tS1", 0, 3000), type: "caption", details: { text: "keep me", fontSize: 64 } } as Clip },
  });
  const r = (await tools.update_caption.execute({ clipId: "cap1", fontSize: 80, color: "#ff0000" }, {})) as any;
  assert.equal(r.ok, true);
  const d = engineStore.getState().clips.cap1.details as any;
  assert.equal(d.text, "keep me");
  assert.equal(d.fontSize, 80);
  assert.equal(d.color, "#ff0000");
});

test("ripple_delete closes the gap", async () => {
  setEngineState({
    tracks: { tV1: track("tV1", "video", "V1", 0) },
    clips: { c1: clip("c1", "A", "tV1", 0, 5000), c2: clip("c2", "B", "tV1", 5000, 10000) },
  });
  const r = (await tools.ripple_delete.execute({ clipId: "c1" }, {})) as any;
  assert.equal(r.ok, true);
  assert.equal(engineStore.getState().clips.c1, undefined);
  assert.equal(engineStore.getState().clips.c2.display.from, 0);
});

test("merge_clips then unmerge_clip", async () => {
  setEngineState({
    sequences: { root: { id: "root", fps: 30, trackOrder: [], durationMs: 0, tracks: {}, trackIds: ["tV1"] } },
    tracks: { tV1: { ...track("tV1", "video", "V1", 0), clipIds: ["c1", "c2"] } as unknown as Track },
    clips: { c1: clip("c1", "A", "tV1", 0, 5000), c2: clip("c2", "B", "tV1", 5000, 10000) },
  });
  const m = (await tools.merge_clips.execute({ clipIds: ["c1", "c2"] }, {})) as any;
  assert.equal(m.ok, true);
  const mergedId = Object.keys(engineStore.getState().clips).find(
    (id) => (engineStore.getState().clips[id] as any).isMerged,
  );
  assert.ok(mergedId, "a merged clip should exist");
  const u = (await tools.unmerge_clip.execute({ clipId: mergedId! }, {})) as any;
  assert.equal(u.ok, true);
});

test("toggle_clip_enabled / set_clip_label / rename_clip", async () => {
  setEngineState({ clips: { c1: clip("c1", "A", "tV1", 0, 5000) } });
  assert.equal((await tools.toggle_clip_enabled.execute({ clipId: "c1", enabled: false }, {}) as any).ok, true);
  assert.equal(engineStore.getState().clips.c1.details?.enabled, false);
  assert.equal((await tools.set_clip_label.execute({ clipId: "c1", color: "red" }, {}) as any).ok, true);
  assert.equal(engineStore.getState().clips.c1.label, "red");
  assert.equal((await tools.rename_clip.execute({ clipId: "c1", name: "Renamed" }, {}) as any).ok, true);
  assert.equal(engineStore.getState().clips.c1.name, "Renamed");
});

test("select_all / select_track", async () => {
  setEngineState({
    tracks: { tV1: { ...track("tV1", "video", "V1", 0), clipIds: ["c1", "c2"] } as unknown as Track },
    clips: { c1: clip("c1", "A", "tV1", 0, 5000), c2: clip("c2", "B", "tV1", 5000, 10000) },
  });
  const a = (await tools.select_all.execute({}, {})) as any;
  assert.equal(a.ok, true);
  assert.equal(engineStore.getState().ui?.selection.length, 2);
  const t = (await tools.select_track.execute({ trackId: "tV1" }, {})) as any;
  assert.equal(t.ok, true);
  assert.equal(engineStore.getState().ui?.selection.length, 2);
});

test("export_video runs through the bridge and requires approval", async () => {
  setEngineState({});
  setExportRunner(async () => ({ ok: true, url: "blob:abc" }));
  assert.ok(APPROVAL_REQUIRED_TOOLS.has("export_video"));
  const r = (await tools.export_video.execute({}, {})) as any;
  assert.equal(r.ok, true);
  assert.equal(r.url, "blob:abc");
  setExportRunner(null);
});

test("list_transitions returns the full real transition registry", async () => {
  setEngineState({});
  const r = (await tools.list_transitions.execute({}, {})) as any;
  assert.equal(r.ok, true);
  const expected = VIDEO_TRANSITIONS.filter((t) => !isTransitionDisabled(t.kind)).length;
  assert.equal(r.count, expected);
  assert.ok(r.count >= 50);
});

test("update_effect updates an applied effect's params", async () => {
  setEngineState({
    clips: {
      c1: {
        ...clip("c1", "A", "tV1", 0, 5000),
        appliedEffects: [{ id: "e1", kind: "brightness", params: { intensity: 0.5 } } as any],
      } as Clip,
    },
  });
  const r = (await tools.update_effect.execute({ clipId: "c1", effectId: "e1", params: { intensity: 0.9 } }, {})) as any;
  assert.equal(r.ok, true);
  const eff = engineStore.getState().clips.c1.appliedEffects.find((e: any) => e.id === "e1");
  assert.equal(eff.params.intensity, 0.9);
});

test("approval policy derives new shared tools from capability-map", () => {
  for (const id of ["export_video", "delete_track", "ripple_delete", "merge_clips", "delete_clip", "remove_silence", "move_media_to_folder"]) {
    assert.ok(APPROVAL_REQUIRED_TOOLS.has(id), `expected ${id} to require approval`);
  }
  for (const id of ["play", "pause", "add_caption", "set_zoom", "select_all", "rename_clip"]) {
    assert.ok(!APPROVAL_REQUIRED_TOOLS.has(id), `expected ${id} to NOT require approval`);
  }
});
