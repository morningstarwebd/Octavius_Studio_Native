import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import {
  ASPECT_PRESETS,
  DEFAULT_SEQUENCE_SETTINGS,
  FRAME_RATE_PRESETS,
  MAX_CANVAS_SIDE,
  RESOLUTION_PRESETS,
  aspectLabel,
  canonicalRational,
  dimensionsForAspect,
  formatFrameRate,
  orientationLabel,
  rationalFromFpsInput,
  validateSequenceSettings,
  type SequenceSettingsValues,
} from "../src/features/editor/settings/sequence-settings-model";
import {
  DEFAULT_APP_PREFERENCES,
  parseAppPreferences,
} from "../src/features/editor/settings/app-preferences";
import { createEmptyProject, reducer } from "../src/features/editor/engine/engine-core";
import { setCanvas, setFps, setProjectName, setSequenceSettings } from "../src/features/editor/engine/commands";
import { formatTimecode } from "../src/lib/format/time";
import {
  selectCanvasSize,
  selectPixelAspect,
  selectTimebase,
} from "../src/features/editor/engine/selectors";

const ROOT = resolve(process.cwd(), "../..");
const values = (over: Partial<SequenceSettingsValues> = {}): SequenceSettingsValues => ({
  ...DEFAULT_SEQUENCE_SETTINGS,
  ...over,
});

test("sequence defaults are the canonical portrait 1080x1920 @ 30 with square pixels", () => {
  assert.deepEqual(DEFAULT_SEQUENCE_SETTINGS, {
    width: 1080,
    height: 1920,
    fps: { num: 30, den: 1 },
    pixelAspect: { num: 1, den: 1 },
  });
  const p = createEmptyProject();
  assert.deepEqual(selectCanvasSize(p), { width: 1080, height: 1920 });
  assert.deepEqual(selectTimebase(p), { num: 30, den: 1 });
  assert.deepEqual(selectPixelAspect(p), { num: 1, den: 1 });
});

test("new projects keep the portrait default in TS and Rust", () => {
  const rust = readFileSync(
    resolve(ROOT, "rust/engine/crates/octavius-core/src/model.rs"),
    "utf8",
  );
  const fn = rust.slice(
    rust.indexOf("pub fn create_empty_project(name: &str)"),
    rust.indexOf("pub fn create_empty_project_without_lanes"),
  );
  assert.match(fn, /width:\s*1080/);
  assert.match(fn, /height:\s*1920/);
  assert.match(fn, /fps:\s*30\.0/);
});

test("all resolution presets are valid and distinct", () => {
  assert.equal(RESOLUTION_PRESETS.length, 5);
  const keys = new Set(RESOLUTION_PRESETS.map((p) => `${p.width}x${p.height}`));
  assert.equal(keys.size, 5);
  for (const preset of RESOLUTION_PRESETS) {
    assert.deepEqual(
      validateSequenceSettings(values({ width: preset.width, height: preset.height })),
      [],
    );
  }
});

test("standard frame rates keep exact rationals", () => {
  assert.equal(FRAME_RATE_PRESETS.length, 8);
  const expected: Record<string, [number, number]> = {
    "23.976": [24000, 1001],
    "24": [24, 1],
    "25": [25, 1],
    "29.97": [30000, 1001],
    "30": [30, 1],
    "50": [50, 1],
    "59.94": [60000, 1001],
    "60": [60, 1],
  };
  for (const [label, [num, den]] of Object.entries(expected)) {
    const preset = FRAME_RATE_PRESETS.find((p) => p.label === `${label} fps`);
    assert.ok(preset, `missing preset ${label}`);
    assert.equal(preset!.fps.num, num, label);
    assert.equal(preset!.fps.den, den, label);
    assert.equal(formatFrameRate(preset!.fps), label);
  }
  assert.notEqual(formatFrameRate({ num: 24000, den: 1001 }), "24");
  assert.notEqual(formatFrameRate({ num: 30000, den: 1001 }), "30");
});

test("custom frame rate input is parsed without rounding presets", () => {
  assert.deepEqual(rationalFromFpsInput("23.976"), { num: 24_000, den: 1_001 });
  assert.deepEqual(rationalFromFpsInput("29.97"), { num: 30_000, den: 1_001 });
  assert.deepEqual(rationalFromFpsInput("24000/1001"), { num: 24_000, den: 1_001 });
  assert.deepEqual(rationalFromFpsInput("25"), { num: 25, den: 1 });
  assert.deepEqual(rationalFromFpsInput("47.5"), { num: 95, den: 2 });
});

test("invalid custom frame rates are rejected, not clamped", () => {
  for (const input of ["", "0", "-5", "abc", "Infinity", "1001", "1/0", "NaN"]) {
    assert.equal(rationalFromFpsInput(input), null, input);
  }
});

test("invalid dimensions and pixel aspects return actionable errors", () => {
  assert.match(validateSequenceSettings(values({ width: 0 }))[0], /Width/);
  assert.match(validateSequenceSettings(values({ height: -1 }))[0], /Height/);
  assert.match(validateSequenceSettings(values({ width: MAX_CANVAS_SIDE + 1 }))[0], /side/);
  assert.match(
    validateSequenceSettings(values({ width: 8_000, height: 8_000 }))[0],
    /area/,
  );
  assert.match(
    validateSequenceSettings(values({ pixelAspect: { num: 0, den: 1 } }))[0],
    /Pixel aspect/,
  );
  assert.match(
    validateSequenceSettings(values({ pixelAspect: { num: 1, den: -1 } }))[0],
    /Pixel aspect/,
  );
  assert.match(
    validateSequenceSettings(values({ pixelAspect: { num: 2_000, den: 1 } }))[0],
    /Pixel aspect/,
  );
  assert.match(
    validateSequenceSettings(values({ fps: { num: 24, den: 0 } }))[0],
    /Frame rate/,
  );
});

test("aspect and orientation presets resolve to one width/height pair", () => {
  for (const aspect of ASPECT_PRESETS) {
    const dims = dimensionsForAspect(1920, aspect);
    assert.equal(dims.width, 1920);
    assert.equal(aspectLabel(dims.width, dims.height), aspect.label);
  }
  assert.equal(orientationLabel(1920, 1080), "Landscape");
  assert.equal(orientationLabel(1080, 1920), "Portrait");
  assert.equal(orientationLabel(1080, 1080), "Square");
});

test("rational normalization removes common factors", () => {
  assert.deepEqual(canonicalRational(48, 2), { num: 24, den: 1 });
  assert.deepEqual(canonicalRational(30000, 1001), { num: 30000, den: 1001 });
});

test("Apply command updates canvas, exact timebase and PAR together", () => {
  const before = createEmptyProject();
  const after = reducer(
    before,
    setSequenceSettings({
      width: 1920,
      height: 1080,
      fpsNum: 24,
      fpsDen: 1,
      parNum: 1,
      parDen: 1,
    }),
  );
  const seq = after.sequences[after.rootSequenceId];
  assert.deepEqual(seq.canvas, { width: 1920, height: 1080 });
  assert.deepEqual(seq.timebase, { num: 24, den: 1 });
  assert.deepEqual(seq.pixelAspect, { num: 1, den: 1 });
  assert.equal(seq.fps, 24);
  assert.equal(before.sequences[before.rootSequenceId].canvas.height, 1920, "candidate not mutated in place");
});

test("Cancel semantics: no command means no state change", () => {
  const before = createEmptyProject();
  const after = reducer(before, { type: "SET_ZOOM", payload: { zoom: 0.2 } });
  assert.deepEqual(selectCanvasSize(after), selectCanvasSize(before));
  assert.deepEqual(selectTimebase(after), selectTimebase(before));
});

test("timeline timecode follows the applied frame rate", () => {
  const at30 = formatTimecode(1250, 30);
  const changed = reducer(
    createEmptyProject(),
    setSequenceSettings({
      width: 1920,
      height: 1080,
      fpsNum: 25,
      fpsDen: 1,
      parNum: 1,
      parDen: 1,
    }),
  );
  const fps = changed.sequences[changed.rootSequenceId].fps;
  const at25 = formatTimecode(1250, fps);
  assert.notEqual(at30, at25);
  assert.equal(at30, "00:00:01:07");
  assert.equal(at25, "00:00:01:06");
});

test("project name is a project-level command, not a sequence mutation", () => {
  const p = createEmptyProject();
  const renamed = reducer(p, setProjectName("  Customer Cut  "));
  assert.equal(renamed.name, "Customer Cut");
  assert.equal(p.name, "Untitled Project");
  assert.deepEqual(renamed.sequences, p.sequences);
  assert.deepEqual(
    reducer(p, setProjectName("   ")).name,
    "Untitled Project",
  );
});

test("missing or malformed canvas keeps the portrait fallback", () => {
  const p = createEmptyProject();
  const broken = {
    ...p,
    sequences: {
      ...p.sequences,
      [p.rootSequenceId]: { ...p.sequences[p.rootSequenceId], canvas: { width: 0, height: 0 } },
    },
  };
  assert.deepEqual(selectCanvasSize(broken), { width: 1080, height: 1920 });
});

test("preferences use safe defaults and reject unknown versions", () => {
  assert.deepEqual(parseAppPreferences(null).timeline, DEFAULT_APP_PREFERENCES.timeline);
  assert.deepEqual(parseAppPreferences({ version: 999, junk: 1 }).timeline, { snapByDefault: true });
  assert.equal(parseAppPreferences({ version: 999, junk: 1 }).junk, 1, "unknown fields preserved");
});

test("preferences v1 snap flag migrates into v2", () => {
  const migrated = parseAppPreferences({ version: 1, snapByDefault: false });
  assert.equal(migrated.version, 2);
  assert.equal(migrated.timeline.snapByDefault, false);
  assert.deepEqual((migrated.legacy as { snapByDefault: boolean }).snapByDefault, false);
});

test("invalid stored preference values fall back individually", () => {
  const parsed = parseAppPreferences({
    version: 2,
    timeline: { snapByDefault: "yes" },
  });
  assert.equal(parsed.timeline.snapByDefault, true);
  assert.equal(parsed.rendering.profile, "rgba8_fast");
});

test("rendering profile preferences are typed and fail safe", () => {
  assert.equal(parseAppPreferences(null).rendering.profile, "rgba8_fast");
  assert.equal(
    parseAppPreferences({ version: 2, rendering: { profile: "rgba16_float_quality" } }).rendering.profile,
    "rgba16_float_quality",
  );
  assert.equal(
    parseAppPreferences({ version: 2, rendering: { profile: "magic" } }).rendering.profile,
    "rgba8_fast",
  );
});

test("native mirroring: Rust has both commands, validation and render invalidation", () => {
  const commands = readFileSync(
    resolve(ROOT, "rust/engine/crates/octavius-core/src/commands.rs"),
    "utf8",
  );
  assert.match(commands, /SET_SEQUENCE_SETTINGS/);
  assert.match(commands, /SET_PROJECT_NAME/);
  const reducer = readFileSync(
    resolve(ROOT, "rust/engine/crates/octavius-core/src/reducer/reduce.rs"),
    "utf8",
  );
  assert.match(reducer, /SetSequenceSettings/);
  const slices = readFileSync(
    resolve(ROOT, "rust/engine/crates/octavius-app/src/changed_slices.rs"),
    "utf8",
  );
  assert.match(slices, /SetSequenceSettings[\s\S]{0,120}SLICE_SEQUENCES/);
  const validation = readFileSync(
    resolve(ROOT, "rust/engine/crates/octavius-core/src/settings_validation.rs"),
    "utf8",
  );
  assert.match(validation, /MAX_CANVAS_PIXELS/);
  assert.match(validation, /fps_den == 0/);
});

// ── Phase 4 P0 (D1/D2/D8/D11): joint fps/timebase mutation boundary ──────────

test("SET_FPS updates fps and timebase atomically (no desync)", () => {
  const before = createEmptyProject();
  const after60 = reducer(before, setFps(60));
  const seq60 = after60.sequences[after60.rootSequenceId];
  assert.deepEqual(seq60.timebase, { num: 60, den: 1 });
  assert.equal(seq60.fps, 60);

  const afterNtsc = reducer(before, setFps(23.976));
  const seqNtsc = afterNtsc.sequences[afterNtsc.rootSequenceId];
  assert.deepEqual(seqNtsc.timebase, { num: 24_000, den: 1_001 });
  assert.ok(Math.abs(seqNtsc.fps - 23.976) < 0.001);
});

test("SET_FPS rejects invalid rates and leaves state untouched", () => {
  const before = createEmptyProject();
  for (const fps of [0, -5, Number.NaN, Number.POSITIVE_INFINITY, 1001]) {
    const after = reducer(before, { type: "SET_FPS", payload: { fps } });
    assert.deepEqual(after.sequences, before.sequences, `fps=${fps} must not mutate sequence`);
  }
});

test("setFps builder does not silently clamp (unified bound in reducer)", () => {
  const before = createEmptyProject();
  const after = reducer(before, setFps(500));
  const seq = after.sequences[after.rootSequenceId];
  assert.equal(seq.fps, 500);
  assert.deepEqual(seq.timebase, { num: 500, den: 1 });
});

test("SET_SEQUENCE_SETTINGS rejects hostile payloads without mutation", () => {
  const before = createEmptyProject();
  const hostile = [
    { width: 1920, height: 1080, fpsNum: 24, fpsDen: 0, parNum: 1, parDen: 1 },
    { width: 1920, height: 1080, fpsNum: 0, fpsDen: 1, parNum: 1, parDen: 1 },
    { width: 0, height: 1080, fpsNum: 24, fpsDen: 1, parNum: 1, parDen: 1 },
    { width: 20_000, height: 100, fpsNum: 24, fpsDen: 1, parNum: 1, parDen: 1 },
    { width: 1920, height: 1080, fpsNum: 24, fpsDen: 1, parNum: 0, parDen: 1 },
    { width: 1920, height: 1080, fpsNum: 2000, fpsDen: 1, parNum: 1, parDen: 1 },
  ];
  for (const payload of hostile) {
    const after = reducer(before, setSequenceSettings(payload));
    assert.deepEqual(after.sequences, before.sequences, `${JSON.stringify(payload)} must be rejected`);
  }
});

test("SET_SEQUENCE_SETTINGS canonicalizes rationals by gcd", () => {
  const before = createEmptyProject();
  const after = reducer(
    before,
    setSequenceSettings({ width: 1920, height: 1080, fpsNum: 48, fpsDen: 2, parNum: 4, parDen: 2 }),
  );
  const seq = after.sequences[after.rootSequenceId];
  assert.deepEqual(seq.timebase, { num: 24, den: 1 });
  assert.deepEqual(seq.pixelAspect, { num: 2, den: 1 });
  assert.equal(seq.fps, 24);
});

test("export snapshot snaps fps-only NTSC rates to exact rationals (D7)", async () => {
  const { createExportSnapshot } = await import("../src/features/editor/render/export/snapshot");
  const project = createEmptyProject();
  const seq = project.sequences[project.rootSequenceId];
  seq.fps = 23.976;
  delete seq.timebase;
  const snap = createExportSnapshot(project);
  assert.equal(snap.fpsNum, 24_000);
  assert.equal(snap.fpsDen, 1_001);
});

test("D9: export snapshot carries canonical pixel aspect; absent/invalid stays absent", async () => {
  const { createExportSnapshot } = await import("../src/features/editor/render/export/snapshot");
  const project = createEmptyProject();
  const seq = project.sequences[project.rootSequenceId];
  // Factory seeds explicit square; the snapshot carries it canonicalized.
  assert.deepEqual(createExportSnapshot(project).pixelAspect, { num: 1, den: 1 });
  seq.pixelAspect = undefined;
  assert.equal(createExportSnapshot(project).pixelAspect, undefined);
  seq.pixelAspect = { num: 16, den: 18 };
  assert.deepEqual(createExportSnapshot(project).pixelAspect, { num: 8, den: 9 });
  seq.pixelAspect = { num: 0, den: 9 };
  assert.equal(createExportSnapshot(project).pixelAspect, undefined);
});

test("D5: ADD_CLIP/TRIM_CLIP grow stored duration; DELETE_CLIP never shrinks it", () => {
  const base = createEmptyProject();
  const rootId = base.rootSequenceId;
  const withTrack = {
    ...base,
    tracks: {
      ...base.tracks,
      v1: { id: "v1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: [] },
    },
    sequences: {
      ...base.sequences,
      [rootId]: { ...base.sequences[rootId], trackIds: ["v1"] },
    },
  } as typeof base;
  const mkClip = (id: string, to: number) => ({
    id, type: "video", trackId: "v1", assetId: null, name: id,
    display: { from: 0, to }, trim: { from: 0, to },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: {}, appliedEffects: [], effectIds: [], keyframeIds: [], metadata: {},
  }) as never;
  const added = reducer(withTrack, { type: "ADD_CLIP", payload: { clip: mkClip("a", 15000), trackId: "v1" } } as never);
  assert.equal(added.sequences[rootId].duration, 15000, "ADD_CLIP beyond stored must grow it");
  const trimmed = reducer(added, {
    type: "TRIM_CLIP",
    payload: { clipId: "a", display: { from: 0, to: 20000 }, trim: { from: 0, to: 20000 } },
  } as never);
  assert.equal(trimmed.sequences[rootId].duration, 20000, "TRIM_CLIP beyond stored must grow it");
  const deleted = reducer(trimmed, { type: "DELETE_CLIP", payload: { clipIds: ["a"] } } as never);
  assert.equal(deleted.sequences[rootId].duration, 20000, "DELETE_CLIP must never shrink stored duration");
});

test("D5: LOAD_PROJECT normalizes stored duration up to content end (ledgered)", () => {
  const base = createEmptyProject();
  const rootId = base.rootSequenceId;
  const payload = {
    ...base,
    sequences: { ...base.sequences, [rootId]: { ...base.sequences[rootId], duration: 2000, trackIds: ["v1"] } },
    tracks: {
      ...base.tracks,
      v1: { id: "v1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["a"] },
    },
    clips: {
      a: {
        id: "a", type: "video", trackId: "v1", assetId: null, name: "a",
        display: { from: 0, to: 5000.5 }, trim: { from: 0, to: 5000 },
        transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
        details: {}, appliedEffects: [], effectIds: [], keyframeIds: [], metadata: {},
      },
    },
  } as never;
  const loaded = reducer(base, { type: "LOAD_PROJECT", payload: { project: payload } } as never);
  assert.equal(loaded.sequences[rootId].duration, 5001);
});

test("TRK-PAIR: REMOVE_TRACK clears the survivor's pairedTrackId", () => {
  const base = createEmptyProject();
  const rootId = base.rootSequenceId;
  const withPair = {
    ...base,
    tracks: {
      ...base.tracks,
      v1: { id: "v1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: [], pairedTrackId: "a1" },
      a1: { id: "a1", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: [], pairedTrackId: "v1" },
    },
    sequences: {
      ...base.sequences,
      [rootId]: { ...base.sequences[rootId], trackIds: ["v1", "a1"] },
    },
  } as typeof base;
  const removed = reducer(withPair, { type: "REMOVE_TRACK", payload: { trackId: "a1" } } as never);
  assert.equal(removed.tracks["a1"], undefined);
  assert.equal(removed.tracks["v1"].pairedTrackId, undefined, "survivor must not dangle at the removed track");
});

test("SET_CANVAS rejects invalid dimensions without mutation", () => {
  const before = createEmptyProject();
  for (const [width, height] of [[0, 1080], [1920, 0], [20_000, 100], [16_384, 16_384]] as const) {
    const after = reducer(before, setCanvas(width, height));
    assert.deepEqual(after.sequences, before.sequences, `${width}x${height} must be rejected`);
  }
  const ok = reducer(before, setCanvas(1920, 1080));
  assert.deepEqual(ok.sequences[ok.rootSequenceId].canvas, { width: 1920, height: 1080 });
});
