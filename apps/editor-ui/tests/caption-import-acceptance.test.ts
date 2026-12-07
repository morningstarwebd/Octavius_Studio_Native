import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { buildSrt } from "@octavius/connector";
import type { ExportClip, ExportSnapshot } from "@octavius/connector";
import { parseCaptionFile, parseSrt } from "../src/features/editor/captions/caption-file-import";
import { cuesToCaptionImport } from "../src/features/editor/captions/caption-import-adapter";
import { planCaptionImport } from "../src/features/editor/captions/caption-import-command";
import { EngineStoreClass } from "../src/features/editor/engine/engine-core";

/**
 * Acceptance pass over representative files, exercising the whole import
 * pipeline: parser → adapter → command plan → store batch → undo/redo →
 * connector export → re-import. The UI file picker/dialog and the native
 * save/reopen path are not reachable from this harness; those stay runtime.
 */

const FIXTURES = join(dirname(fileURLToPath(import.meta.url)), "fixtures", "caption-import");
const STYLE = { fontSize: 32, fontFamily: "Inter-Bold", fontUrl: "https://example.invalid/i.woff2" };

function snapshot(clips: ExportClip[]): ExportSnapshot {
  return {
    version: 2, evaluatorVersion: 1, sceneRevision: 1, id: "acceptance", name: "Acceptance",
    fps: 30, width: 1920, height: 1080, durationMs: 60_000, startFrame: 0, endFrame: 1800,
    totalFrames: 1800, background: { type: "color", value: "#000" },
    tracks: [{ id: "T1", type: "caption", group: "subtitle", name: "S1", order: 0, locked: false, muted: false, hidden: false, clipIds: clips.map((c) => c.id) }],
    clips, transitions: [], keyframesByClip: {}, fonts: [], globalGrading: { enabled: false, params: {} },
  };
}

function importInto(store: EngineStoreClass, text: string, fileName: string) {
  const parsed = parseCaptionFile(text);
  const specs = cuesToCaptionImport(parsed.cues);
  let n = 0;
  const plan = planCaptionImport({
    specs, style: STYLE, scale: 0.85, sourceName: fileName, format: parsed.format, makeId: () => `cap${++n}`,
  });
  store.beginBatch();
  for (const command of plan.commands) store.dispatch(command);
  store.endBatch(`Import ${fileName}`);
  return { parsed, specs, plan };
}

test("SRT acceptance: parse → import → undo/redo → export → re-import", () => {
  const text = readFileSync(join(FIXTURES, "acceptance.srt"), "utf8");
  const store = new EngineStoreClass();
  const { parsed, specs, plan } = importInto(store, text, "acceptance.srt");

  assert.equal(parsed.format, "srt");
  assert.equal(parsed.cues.length, 5);
  assert.equal(parsed.warnings.length, 0, JSON.stringify(parsed.warnings));
  assert.equal(specs.length, 5);
  assert.ok(specs.every((s) => s.wordTimingSource === "synthetic"), "word timings are marked derived");

  // Authored 50 ms cue is preserved, not stretched to the caption minimum.
  assert.equal(specs[2].to - specs[2].from, 50);
  // Overlap: the earlier cue is trimmed, the later one keeps its authored start.
  assert.deepEqual(
    [specs[3].from, specs[3].to, specs[4].from, specs[4].to],
    [6000, 8000, 8000, 9000],
  );

  store.undo();
  assert.equal(store.getState().clips[plan.clipIds[0]], undefined, "one undo reverts the whole import");
  store.redo();
  assert.equal(store.getState().clips[plan.clipIds[0]].display.from, specs[0].from);
  assert.deepEqual(
    (store.getState().clips[plan.clipIds[1]].details.words as { word: string }[]).map((w) => w.word),
    ["This", "line", "spans", "two", "rows."],
    "word details survive undo/redo",
  );

  const state = store.getState();
  const clips = plan.clipIds.map((id) => {
    const c = state.clips[id];
    return {
      id: c.id, type: "caption", trackId: c.trackId, name: c.name,
      display: c.display, trim: c.trim, transform: c.transform, details: c.details,
      appliedEffects: [], keyframeIds: [],
    } as ExportClip;
  });
  const exported = buildSrt(snapshot(clips));
  const reimported = parseSrt(exported);
  assert.equal(reimported.warnings.length, 0, exported);
  assert.deepEqual(
    reimported.cues.map((c) => [c.startMs, c.endMs, c.text]),
    specs.map((s) => [s.from, s.to, s.text]),
    "export → re-import preserves timing and text",
  );
});

test("VTT acceptance: metadata preserved, NOTE skipped, markup never discarded", () => {
  const text = readFileSync(join(FIXTURES, "acceptance.vtt"), "utf8");
  const parsed = parseCaptionFile(text);

  assert.equal(parsed.format, "vtt");
  assert.equal(parsed.cues.length, 2);
  assert.equal(parsed.cues[0].id, "cue-1");
  assert.equal(parsed.cues[0].settings, "align:start line:90%");

  const specs = cuesToCaptionImport(parsed.cues);
  assert.equal(specs.length, 2);
  assert.equal(specs[0].text, "First VTT caption.");
  assert.match(specs[1].text, /<i>styled<\/i>/, "markup is kept literally, never silently dropped");
  assert.equal(specs[1].text.split("\n").length, 2, "multiline VTT text is preserved");
});

test("imported clip payloads survive JSON serialization with word maps intact", () => {
  const text = readFileSync(join(FIXTURES, "acceptance.srt"), "utf8");
  const store = new EngineStoreClass();
  const { plan } = importInto(store, text, "acceptance.srt");
  const clip = store.getState().clips[plan.clipIds[0]];
  const restored = JSON.parse(JSON.stringify(clip)) as typeof clip;
  assert.deepEqual(restored.display, clip.display);
  assert.deepEqual(restored.details.words, clip.details.words);
  assert.equal(restored.details.wordTimingSource, "synthetic");
  assert.deepEqual(restored.metadata?.importedCaptionFile, { format: "srt" });
});
