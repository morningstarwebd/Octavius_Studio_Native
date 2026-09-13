/**
 * Export guard tests — snapshot validation must never silently drop content.
 *
 * Verifies the export guard: motion-graphic / illustration / overlay clip
 * types in the export range block export; out-of-range or hidden-track ones
 * are skipped; partially-supported types only warn.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { validateSnapshot } from "../src/features/editor/render/shared/snapshot-validator";
import type { ExportSnapshot, ExportClip, ExportTransition } from "../src/features/editor/render/export/types";
import { getFamily } from "../src/features/editor/transitions/family-map";
import { resolveParameters } from "../src/features/editor/transitions/pipeline";

/** Mirrors the production mapping in render/export/snapshot.ts. */
function makeTransition(overrides?: Partial<ExportTransition>): ExportTransition {
  const kind = "cross-dissolve";
  return {
    id: "trans-1",
    kind,
    outgoingClipId: "clip-1",
    incomingClipId: null,
    durationMs: 500,
    alignment: "center",
    easing: "linear",
    params: {},
    reverse: false,
    family: getFamily(kind) ?? "",
    shader: kind,
    resolvedControls: resolveParameters(kind, {}),
    ...overrides,
  };
}

function makeSnapshot(overrides?: Partial<ExportSnapshot>): ExportSnapshot {
  const snapshot: ExportSnapshot = {
    version: 2,
    evaluatorVersion: 1,
    sceneRevision: 0,
    id: "test-project",
    name: "Test Project",
    fps: 30,
    width: 1920,
    height: 1080,
    durationMs: 10000,
    startFrame: 0,
    endFrame: 300,
    totalFrames: 300,
    background: { type: "color", value: "#000000" },
    tracks: [
      {
        id: "track-1",
        type: "video",
        group: "video",
        name: "Video Track",
        order: 0,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: ["clip-1"],
      },
    ],
    clips: [
      {
        id: "clip-1",
        type: "video",
        trackId: "track-1",
        name: "Test Clip",
        display: { from: 0, to: 5000 },
        trim: { from: 0, to: 5000 },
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
        details: { src: "test.mp4" },
        appliedEffects: [],
        keyframeIds: [],
      },
    ],
    transitions: [],
    keyframesByClip: {},
    fonts: [],
    globalGrading: { enabled: false, params: {} },
    ...overrides,
  };
  return snapshot;
}

function makeNonRenderableClip(type: string): ExportClip {
  return {
    id: `clip-${type}`,
    type: type as ExportClip["type"],
    trackId: "track-1",
    name: type,
    display: { from: 0, to: 5000 },
    trim: { from: 0, to: 5000 },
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
    details: {},
    appliedEffects: [],
    keyframeIds: [],
  };
}

test("valid snapshot passes with no structural errors", () => {
  const result = validateSnapshot(makeSnapshot());
  assert.equal(result.valid, true);
  assert.equal(result.structural.length, 0);
});

test("motion-graphic clip in export range blocks export", () => {
  for (const type of ["motion-graphic", "illustration", "overlay"]) {
    const snap = makeSnapshot({ clips: [makeNonRenderableClip(type)] });
    const result = validateSnapshot(snap);
    assert.equal(result.valid, false, `type "${type}" should block export`);
    assert.ok(
      result.structural.some((e) => e.type === "unsupported_clip_type"),
      `type "${type}" should report unsupported_clip_type`,
    );
  }
});

test("non-renderable clip outside export range is skipped", () => {
  const clip = makeNonRenderableClip("overlay");
  clip.display = { from: 100000, to: 200000 };
  const snap = makeSnapshot({ clips: [clip] });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true, "out-of-range non-goal clip must not block export");
});

test("non-renderable clip on hidden track is skipped", () => {
  const snap = makeSnapshot({
    clips: [makeNonRenderableClip("overlay")],
    tracks: [
      {
        id: "track-1",
        type: "video",
        group: "video",
        name: "Video Track",
        order: 0,
        locked: false,
        muted: false,
        hidden: true,
        clipIds: ["clip-1"],
      },
    ],
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true, "hidden-track non-goal clip must not block export");
});

test("shape clip is fully supported (Phase 8)", () => {
  const snap = makeSnapshot({
    clips: [makeNonRenderableClip("shape")],
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true, "shape is fully supported — no structural errors");
  assert.ok(
    !result.semantic.some((w) => w.type === "unsupported_clip_type"),
    "shape must not emit unsupported_clip_type warning",
  );
});

test("valid masks pass validation (Phase 8)", () => {
  const clip = makeNonRenderableClip("video");
  clip.details.masks = {
    masks: [
      { type: "rectangle", x: 0.5, y: 0.5, width: 0.5, height: 1.0, enabled: true },
      { type: "custom", points: [{ x: 0.2, y: 0.2 }, { x: 0.8, y: 0.2 }, { x: 0.5, y: 0.8 }] },
    ],
  };
  const result = validateSnapshot(makeSnapshot({ clips: [clip] }));
  assert.equal(result.valid, true);
});

test("unknown mask type is a structural error (Phase 8)", () => {
  const clip = makeNonRenderableClip("video");
  clip.details.masks = { masks: [{ type: "heptagon", x: 0.5, y: 0.5 }] };
  const result = validateSnapshot(makeSnapshot({ clips: [clip] }));
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "invalid_mask"));
});

test("custom mask with fewer than 3 points is a structural error (Phase 8)", () => {
  const clip = makeNonRenderableClip("video");
  clip.details.masks = { masks: [{ type: "custom", points: [{ x: 0.2, y: 0.2 }] }] };
  const result = validateSnapshot(makeSnapshot({ clips: [clip] }));
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "invalid_mask"));
});

test("disabled invalid mask is skipped (Phase 8)", () => {
  const clip = makeNonRenderableClip("video");
  clip.details.masks = { masks: [{ type: "heptagon", enabled: false }] };
  const result = validateSnapshot(makeSnapshot({ clips: [clip] }));
  assert.equal(result.valid, true, "disabled masks are skipped like the preview");
});

test("out-of-range mask opacity is a semantic warning (Phase 8)", () => {
  const clip = makeNonRenderableClip("video");
  clip.details.masks = { masks: [{ type: "rectangle", opacity: 1.5 }] };
  const result = validateSnapshot(makeSnapshot({ clips: [clip] }));
  assert.equal(result.valid, true);
  assert.ok(result.semantic.some((w) => w.type === "parameter_out_of_range"));
});

test("valid shape clip passes validation (Phase 8)", () => {
  const clip = makeNonRenderableClip("shape");
  clip.details.backgroundColor = "#ff0000";
  clip.details.borderRadius = 25;
  const result = validateSnapshot(makeSnapshot({ clips: [clip] }));
  assert.equal(result.valid, true);
});

test("non-canonical shape fill is a structural error (Phase 8)", () => {
  const clip = makeNonRenderableClip("shape");
  clip.details.backgroundColor = "red";
  const result = validateSnapshot(makeSnapshot({ clips: [clip] }));
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "invalid_shape"));
});

test("snapshot version is frozen at the canonical contract", async () => {
  const { SNAPSHOT_VERSION, CANONICAL_KEYFRAME_PROPERTIES } = await import(
    "../src/features/editor/render/export/types"
  );
  assert.equal(SNAPSHOT_VERSION, 2);
  assert.equal(CANONICAL_KEYFRAME_PROPERTIES.rotate, "rotate");
  assert.equal(CANONICAL_KEYFRAME_PROPERTIES.scaleX, "scaleX");
});

// ─── Phase 1.5: Validation layer tests ──────────────────────────────────────

test("version mismatch is a structural error", () => {
  const snap = makeSnapshot({ version: 1 });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "version_mismatch"));
});

test("transition referencing non-existent outgoing clip is a structural error", () => {
  const snap = makeSnapshot({
    transitions: [
      makeTransition({ outgoingClipId: "nonexistent" }),
    ],
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "invalid_transition_reference"));
});

test("transition referencing non-existent incoming clip is a structural error", () => {
  const snap = makeSnapshot({
    transitions: [
      makeTransition({ incomingClipId: "nonexistent" }),
    ],
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "invalid_transition_reference"));
});

test("unknown keyframe property is a structural error", () => {
  const snap = makeSnapshot({
    keyframesByClip: {
      "clip-1": {
        bogusProp: {
          property: "bogusProp",
          keyframes: [{ id: "kf-1", time: 0, value: 1, interpolation: "linear" }],
          defaultValue: 1,
        },
      },
    },
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "unknown_keyframe_property"));
});

test("canonical keyframe property passes validation", () => {
  const snap = makeSnapshot({
    keyframesByClip: {
      "clip-1": {
        x: {
          property: "x",
          keyframes: [{ id: "kf-1", time: 0, value: 100, interpolation: "linear" }],
          defaultValue: 100,
        },
        opacity: {
          property: "opacity",
          keyframes: [{ id: "kf-2", time: 0, value: 0.5, interpolation: "linear" }],
          defaultValue: 0.5,
        },
      },
    },
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true);
});

test("effect-param keyframe track passes validation", () => {
  const snap = makeSnapshot({
    clips: [
      {
        id: "clip-1",
        type: "video",
        trackId: "track-1",
        name: "Test Clip",
        display: { from: 0, to: 5000 },
        trim: { from: 0, to: 5000 },
        transform: {
          x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
          flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
        },
        details: { src: "test.mp4" },
        appliedEffects: [
          { id: "fx-1", kind: "blur", params: { radius: 10 }, enabled: true },
        ],
        keyframeIds: [],
      },
    ],
    keyframesByClip: {
      "clip-1": {
        "effect.fx-1.radius": {
          property: "effect.fx-1.radius",
          keyframes: [{ id: "kf-1", time: 0, value: 5, interpolation: "linear" }],
          defaultValue: 5,
        },
      },
    },
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true);
});

test("legacy details.crop object is a structural error", () => {
  const snap = makeSnapshot({
    clips: [
      {
        id: "clip-1",
        type: "video",
        trackId: "track-1",
        name: "Test Clip",
        display: { from: 0, to: 5000 },
        trim: { from: 0, to: 5000 },
        transform: {
          x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
          flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
        },
        details: { src: "test.mp4", crop: { x: 0, y: 0, width: 100, height: 100 } },
        appliedEffects: [],
        keyframeIds: [],
      },
    ],
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "unmigrated_legacy_field"));
});

test("transition with non-positive duration is a semantic warning", () => {
  const snap = makeSnapshot({
    transitions: [
      makeTransition({ durationMs: 0 }),
    ],
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true, "zero-duration transition should not block export");
  assert.ok(result.semantic.some((w) => w.type === "unknown_transition_kind"));
});

// ─── Phase 6/7: Typography validation tests ─────────────────────────────────

function makeTextSnapshot(details: Record<string, unknown>): ExportSnapshot {
  const snap = makeSnapshot();
  snap.clips = [
    {
      id: "clip-1",
      type: "text",
      trackId: "track-1",
      name: "Caption",
      display: { from: 0, to: 5000 },
      trim: { from: 0, to: 5000 },
      transform: {
        x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
        flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
      },
      details,
      appliedEffects: [],
      keyframeIds: [],
    },
  ];
  return snap;
}

test("valid typography passes validation", () => {
  const snap = makeTextSnapshot({
    text: "Hello",
    fontSize: 48,
    words: [{ word: "Hello", start: 0, end: 500 }],
    animation: "fadeIn",
    wordColors: { 0: "#ff0000" },
  });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true, `valid typography should pass: ${JSON.stringify(result.structural)}`);
});

test("malformed word entry is a structural error", () => {
  const snap = makeTextSnapshot({ text: "Hello", words: [{ start: 0 }] });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "invalid_typography"));
});

test("non-integer word override key is a structural error", () => {
  const snap = makeTextSnapshot({ text: "Hello", wordColors: { foo: "#ffffff" } });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, false);
  assert.ok(result.structural.some((e) => e.type === "invalid_typography"));
});

test("unknown animation kind is a semantic warning", () => {
  const snap = makeTextSnapshot({ text: "Hello", animation: "wiggle" });
  const result = validateSnapshot(snap);
  assert.equal(result.valid, true, "unknown animation kind must not block export");
  assert.ok(result.semantic.some((w) => w.type === "unknown_animation_kind"));
});
