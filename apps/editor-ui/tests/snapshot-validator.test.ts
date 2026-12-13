/**
 * Export guard tests — snapshot validation must never silently drop content.
 *
 * Verifies the export guard: motion-graphic / illustration / overlay clip
 * types in the export range block export; out-of-range or hidden-track ones
 * are skipped; partially-supported types only warn.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  validateSnapshot,
  classifyKeyframeName,
  DEFERRED_KEYFRAME_NAMES,
} from "../src/features/editor/render/shared/snapshot-validator";
import type { ExportSnapshot, ExportClip, ExportTransition } from "../src/features/editor/render/export/types";
import { CANONICAL_KEYFRAME_PROPERTIES } from "../src/features/editor/render/export/types";
import { getFamily } from "../src/features/editor/transitions/family-map";
import { resolveUniformBag } from "../src/features/editor/transitions/params";
import { getTransitionDef } from "../src/features/editor/data/video-transitions";
import { TRANSITION_DEFAULT_UNIFORMS } from "../src/features/editor/transitions/uniform-defaults";

/** Mirrors the production mapping in render/export/snapshot.ts. */
function makeTransition(overrides?: Partial<ExportTransition>): ExportTransition {
  const kind = "ocx-cross-dissolve";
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
    resolvedControls: resolveUniformBag(getTransitionDef(kind), {}, TRANSITION_DEFAULT_UNIFORMS[kind]),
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

// ─── GATE 3A.3 — the gate actually gates, and the F.4 carve-out is closed ───
//
// PREMISE CHECKED FIRST. The ledger said "snapshot-validator.ts never called in
// the pipeline". That is **false**: `export-controller.ts` calls
// `validateSnapshot` and throws on `!validation.valid`. What was genuinely
// missing:
//   (a) no test that the ENFORCEMENT exists — the throw could be deleted and
//       every test in this file would still pass;
//   (b) the App. F.4 carve-out at `:260-261`, where volume/playbackRate/timeRemap
//       keyframe tracks were accepted *silently*.
// A third gap was found and is deliberately NOT fixed here: the connector export
// path (`interchange/adapter.ts`, 2 sites, reachable from
// `connector-export-modal.tsx`) builds a snapshot with no validation at all.
// Making that path start rejecting is a behaviour change on a working export, so
// it is recorded as **D-13** for an explicit decision instead of being changed
// under the guise of this item (I.6).

/** Snapshot with one keyframe track per entry (`name` → default value). */
function makeKeyframeSnapshot(tracks: Record<string, number>): ExportSnapshot {
  const propMap: Record<string, unknown> = {};
  let i = 0;
  for (const [name, value] of Object.entries(tracks)) {
    propMap[name] = {
      property: name,
      keyframes: [{ id: `kf-${i}`, time: 0, value, interpolation: "linear" }],
      defaultValue: value,
    };
    i += 1;
  }
  return makeSnapshot({ keyframesByClip: { "clip-1": propMap } } as Partial<ExportSnapshot>);
}

test("a semantic warning can never block export (valid is structural-only)", () => {
  // This invariant is what makes closing the carve-out safe. `valid` is
  // `structural.length === 0`, so reporting a deferred track cannot abort an
  // export that works today. If this ever inverts, the warn-only fix becomes a
  // breaking change and this test is the alarm.
  const result = validateSnapshot(makeKeyframeSnapshot({ playbackRate: 1 }));
  assert.equal(result.valid, true, "a warning must never abort an export");
  assert.equal(result.structural.length, 0, "a deferred track must not be a structural error");
  assert.ok(result.semantic.length > 0, "precondition: this snapshot does warn");
});

test("deferred audio/timing tracks are reported, not silently accepted (F.4 closed)", () => {
  // Only `playbackRate` is genuinely deferred at the *name* level. See
  // "volume and timeRemap are already canonical names" below for why listing
  // them here was a stale premise, not a fix.
  for (const name of ["playbackRate"]) {
    const result = validateSnapshot(makeKeyframeSnapshot({ [name]: 1 }));
    assert.equal(
      result.valid,
      true,
      `${name} must still be ACCEPTED — the carve-out is closed warn-only, not by rejecting`,
    );
    assert.ok(
      result.semantic.some((w) => w.type === "deferred_keyframe_property" && w.message.includes(name)),
      `${name} must produce a deferred_keyframe_property warning naming it (was silent before GATE 3A.3)`,
    );
    assert.equal(
      result.structural.some((e) => e.type === "unknown_keyframe_property"),
      false,
      `${name} must not be reclassified as unknown — that would abort every export carrying it`,
    );
  }
});

test("volume and timeRemap are already canonical NAMES (the value deferral is the writer's)", () => {
  // The staleness pin. The original carve-out claimed all three deferred
  // properties were "accepted WITHOUT validation", but it ran after the
  // canonical check — so for these two the carve-out branch was dead code and
  // the comment was wrong. Asserting the canonical verdict here means the
  // comment cannot silently rot back into that state.
  for (const name of ["volume", "timeRemap"]) {
    assert.equal(
      classifyKeyframeName(name),
      "canonical",
      `${name} is in CANONICAL_KEYFRAME_PROPERTIES — it must classify as canonical, not deferred`,
    );
    const result = validateSnapshot(makeKeyframeSnapshot({ [name]: 1 }));
    assert.equal(result.valid, true, `${name} must be accepted`);
    assert.equal(
      result.semantic.some((w) => w.type === "deferred_keyframe_property"),
      false,
      `${name} is canonical by name — warning on it would be a false positive`,
    );
  }
  // The two deferral sets are different on purpose and must stay different:
  // validator = name-level (1 name), writer = value-level (3 names).
  assert.deepEqual(
    [...DEFERRED_KEYFRAME_NAMES].sort(),
    ["playbackRate"],
    "the validator's deferred set is name-level; the writer's 3-name passthrough set is a value-level concern",
  );
});

test("canonical and effect-param tracks do NOT warn (no false positives)", () => {
  const canonical = validateSnapshot(makeKeyframeSnapshot({ x: 100, opacity: 0.5 }));
  assert.equal(canonical.valid, true);
  assert.equal(
    canonical.semantic.some((w) => w.type === "deferred_keyframe_property"),
    false,
    "a canonical track must stay silent",
  );

  const effectParam = validateSnapshot(
    makeSnapshot({
      keyframesByClip: {
        "clip-1": {
          "effect.fx-1.amount": {
            property: "effect.fx-1.amount",
            keyframes: [{ id: "kf-1", time: 0, value: 1, interpolation: "linear" }],
            defaultValue: 1,
          },
        },
      },
    } as Partial<ExportSnapshot>),
  );
  assert.equal(effectParam.valid, true);
  assert.equal(
    effectParam.semantic.some((w) => w.type === "deferred_keyframe_property"),
    false,
    "an effect-param track must stay silent",
  );
});

test("an unknown track is still structural, and is NOT reported as deferred", () => {
  // The discrimination that matters: `deferred` must not swallow `unknown`, or
  // the validator would stop catching genuinely bogus properties.
  const result = validateSnapshot(makeKeyframeSnapshot({ bogusProp: 1 }));
  assert.equal(result.valid, false, "an unknown property must still abort the export");
  assert.ok(result.structural.some((e) => e.type === "unknown_keyframe_property"));
  assert.equal(
    result.semantic.some((w) => w.type === "deferred_keyframe_property"),
    false,
    "an unknown property must not be downgraded to a warning",
  );
});

test("classifyKeyframeName returns distinct verdicts", () => {
  // The four-way distinction IS the fix. Collapsing `deferred` into either
  // neighbour is exactly how the carve-out became invisible: as `canonical` it
  // was silently accepted; as `unknown` it would abort every export with a
  // playbackRate keyframe.
  assert.equal(classifyKeyframeName("x"), "canonical");
  assert.equal(classifyKeyframeName("opacity"), "canonical");
  // volume/timeRemap are canonical by NAME — the writer defers their VALUES.
  assert.equal(classifyKeyframeName("volume"), "canonical");
  assert.equal(classifyKeyframeName("timeRemap"), "canonical");
  assert.equal(classifyKeyframeName("effect.fx-1.amount"), "effect-param");
  assert.equal(classifyKeyframeName("mask.m1.tx"), "mask-track");
  // playbackRate is the one name that is not canonical at all.
  assert.equal(classifyKeyframeName("playbackRate"), "deferred");
  assert.equal(classifyKeyframeName("bogusProp"), "unknown");
  assert.equal(classifyKeyframeName(""), "unknown");
  // Case sensitivity: the snapshot writer emits these exact names, so a
  // differently-cased variant is genuinely unknown rather than deferred.
  assert.equal(classifyKeyframeName("Volume"), "unknown");
});

// ---------------------------------------------------------------------------
// The enforcement itself, pinned at the call site.
//
// The tests above prove `validateSnapshot` *reports* correctly. None of them
// prove the export pipeline *acts* on the report: deleting the `throw` in
// `store/use-download-state.ts` would leave all 30+ of them green while the
// gate stopped gating. That is the specific gap item 3 names ("the contract
// gate must actually gate").
//
// The scan is a pure function over source text so the guard is negatively
// testable by feeding it mutated copies — the frozen file is never modified to
// prove its guard fires. Comments are stripped first: prose is not a call.
// ---------------------------------------------------------------------------

const HERE = dirname(fileURLToPath(import.meta.url));
const EXPORT_CONTROLLER = join(
  HERE,
  "..",
  "src",
  "features",
  "editor",
  "store",
  "use-download-state.ts",
);

function stripComments(text: string): string {
  return text
    .replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " "))
    .replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

/** An invalid snapshot must abort the export, not merely be noticed. */
// No `s` flag: this pattern matches newlines via `[^}]*`, not `.`, so the flag
// would be a no-op that only trips TS1501 under this tsconfig.
const ENFORCES_RE = /if\s*\(\s*!\s*validation\.valid\s*\)\s*\{[^}]*throw\b/;

function assertExportPipelineEnforcesValidation(code: string): void {
  if (!/const\s+validation\s*=\s*validateSnapshot\(/.test(code)) {
    throw new Error("the export pipeline no longer calls validateSnapshot — nothing gates the snapshot");
  }
  if (!ENFORCES_RE.test(code)) {
    throw new Error("an invalid snapshot does not abort the export — the gate does not gate");
  }
}

const REAL_EXPORT_CONTROLLER = stripComments(readFileSync(EXPORT_CONTROLLER, "utf8"));

test("the export pipeline enforces validation (throws on an invalid snapshot)", () => {
  assertExportPipelineEnforcesValidation(REAL_EXPORT_CONTROLLER);
});

test("the enforcement guard FIRES when the throw is removed", () => {
  // Negative test for the guard: without it, a guard that never throws is
  // indistinguishable from an export path that genuinely enforces.
  const noThrow = REAL_EXPORT_CONTROLLER.replace(
    /if\s*\(\s*!\s*validation\.valid\s*\)\s*\{[\s\S]*?\n  \}/,
    "if (!validation.valid) { logValidationResult(validation); }",
  );
  assert.notEqual(
    noThrow,
    REAL_EXPORT_CONTROLLER,
    "precondition: the mutation actually changed the source",
  );
  assert.throws(
    () => assertExportPipelineEnforcesValidation(noThrow),
    /does not abort the export/,
    "a validation result that is inspected but not enforced must be caught",
  );
});

test("the enforcement guard FIRES when the validator is not called at all", () => {
  const noCall = REAL_EXPORT_CONTROLLER.replace(/const\s+validation\s*=\s*validateSnapshot\([^)]*\);/, "");
  assert.notEqual(noCall, REAL_EXPORT_CONTROLLER, "precondition: the mutation actually changed the source");
  assert.throws(
    () => assertExportPipelineEnforcesValidation(noCall),
    /no longer calls validateSnapshot/,
    "an unvalidated export path must be caught",
  );
});

test("the enforcement guard does NOT accept an enforcement mentioned only in a comment", () => {
  const commented = REAL_EXPORT_CONTROLLER.replace(
    /if\s*\(\s*!\s*validation\.valid\s*\)\s*\{[\s\S]*?\n  \}/,
    "/* if (!validation.valid) { throw new Error('Invalid snapshot') } */",
  );
  assert.throws(
    () => assertExportPipelineEnforcesValidation(stripComments(commented)),
    /does not abort the export/,
    "a commented-out throw must not satisfy the guard",
  );
});

// ---------------------------------------------------------------------------
// The TS ↔ Rust boundary: the name sets must agree.
//
// `snapshot-validator.ts` is a declared mirror of the Rust validator, and the
// canonical-name set is the frozen contract shared with the native runtime
// (types.ts: "the SINGLE source of truth"). The two sets agreeing is the whole
// point of the boundary — if TS starts accepting a track Rust rejects (or vice
// versa) the same project exports on one side and aborts on the other, with no
// test anywhere else to notice.
//
// The scan is a pure function over source text, so the guard is negatively
// testable by feeding it mutated copies — the Rust file is never edited to prove
// its guard fires. This is the same pattern as the export-controller guard above.
// ---------------------------------------------------------------------------

const RUST_VALIDATOR_SRC = join(
  HERE,
  "..",
  "..",
  "..",
  "rust",
  "export",
  "crates",
  "snapshot",
  "src",
  "validate.rs",
);

/** Drop Rust line comments (`//` and `///`) so prose can never be read as data. */
function stripRustComments(text: string): string {
  return text.replace(/\/\/.*$/gm, " ");
}

/**
 * Extract a `const NAME: &[&str] = &[...];` string-array literal from Rust source.
 * Throws if the constant is gone, so a rename surfaces as a failure rather than
 * a silently empty comparison.
 */
function parseRustStringArray(code: string, constName: string): string[] {
  const re = new RegExp(`const\\s+${constName}\\s*:\\s*&\\[&str\\]\\s*=\\s*&\\[([\\s\\S]*?)\\];`);
  const match = re.exec(code);
  if (!match) {
    throw new Error(
      `"${constName}" not found in ${RUST_VALIDATOR_SRC} — renamed or removed? update this guard`,
    );
  }
  return [...match[1].matchAll(/"([^"]*)"/g)].map((m) => m[1]);
}

const REAL_RUST_VALIDATOR = stripRustComments(readFileSync(RUST_VALIDATOR_SRC, "utf8"));

test("the TS canonical keyframe set equals the Rust validator's", () => {
  const ts = Object.values(CANONICAL_KEYFRAME_PROPERTIES);
  const rust = parseRustStringArray(REAL_RUST_VALIDATOR, "CANONICAL_KEYFRAME_NAMES");
  assert.deepEqual(
    [...ts].sort(),
    [...rust].sort(),
    "the canonical keyframe contract has drifted across the TS↔Rust boundary",
  );
});

test("the TS deferred keyframe set equals the Rust validator's", () => {
  // The specific thing GATE 3A.3 corrected: TS listed three deferred names while
  // Rust lists one, because two of the three were already canonical.
  const rust = parseRustStringArray(REAL_RUST_VALIDATOR, "DEFERRED_KEYFRAME_NAMES");
  assert.deepEqual(
    [...DEFERRED_KEYFRAME_NAMES].sort(),
    [...rust].sort(),
    "the deferred keyframe set has drifted across the TS↔Rust boundary",
  );
  assert.deepEqual(rust, ["playbackRate"], "Rust's deferred set is name-level and single");
});

test("the Rust-source guard is falsifiable (a mutated source changes the verdict)", () => {
  // Negative control. Without this, a parser that always returned the expected
  // value would pass the parity tests above no matter what the Rust file said.
  const mutated = REAL_RUST_VALIDATOR.replace(
    /const\s+DEFERRED_KEYFRAME_NAMES\s*:\s*&\[&str\]\s*=\s*&\[[^\]]*\]/,
    'const DEFERRED_KEYFRAME_NAMES: &[&str] = &["playbackRate", "volume"]',
  );
  assert.notEqual(mutated, REAL_RUST_VALIDATOR, "precondition: the mutation actually changed the source");
  assert.deepEqual(
    parseRustStringArray(mutated, "DEFERRED_KEYFRAME_NAMES"),
    ["playbackRate", "volume"],
    "the parser must reflect the source it is given, not a hardcoded expectation",
  );

  const renamed = REAL_RUST_VALIDATOR.replace(/DEFERRED_KEYFRAME_NAMES/g, "SOMETHING_ELSE");
  assert.throws(
    () => parseRustStringArray(renamed, "DEFERRED_KEYFRAME_NAMES"),
    /renamed or removed/,
    "a renamed constant must fail loudly, not compare against an empty list",
  );
});

test("Rust comments cannot satisfy the parity guard", () => {
  // A commented-out entry must not count as a real one — otherwise deleting a
  // name and leaving a comment about it would keep the boundary looking intact.
  const withComment = [
    'const DEFERRED_KEYFRAME_NAMES: &[&str] = &["playbackRate"];',
    '// const DEFERRED_KEYFRAME_NAMES: &[&str] = &["volume", "timeRemap"];',
  ].join("\n");
  assert.deepEqual(
    parseRustStringArray(stripRustComments(withComment), "DEFERRED_KEYFRAME_NAMES"),
    ["playbackRate"],
  );
});
