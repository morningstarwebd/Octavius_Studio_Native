/**
 * tests/transition-visual-target-guard.test.ts
 *
 * PREVIEW_FIX Phase 6 — video transitions attach to visual clips only.
 * A selected audio clip must never capture a video transition, even when the
 * playhead sits over a video clip. Guard lives at three layers (panels pick
 * a visual target; TS + Rust reducers reject the rest; eval skips malformed
 * stored transitions) — this file pins the TS layers.
 *
 * Also pins PREVIEW_FIX 4.1 finiteControlValue + 4.2 adjustment fallback
 * identity (brightness/contrast/saturation fall back to 100, never 0).
 *
 * RUN: node --import tsx --test tests/transition-visual-target-guard.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  createEmptyProject,
  engineStore,
  isVisualTransitionTarget,
  resolveVisualTransitionTarget,
  type Clip,
  type Project,
} from "../src/features/editor/engine/engine-core";
import { applyTransition, updateTransition } from "../src/features/editor/engine/commands";
import {
  ADJUSTMENT_DEFS,
  isAdjustmentKey,
} from "../src/features/editor/engine/adjustment-effects";
import { finiteControlValue } from "../src/features/editor/panels/components/finite-control";

function visualClip(id: string, trackId: string, type: Clip["type"] = "video"): Clip {
  return {
    id,
    type,
    trackId,
    name: id,
    display: { from: 0, to: 2000 },
    trim: { from: 0, to: 4000 },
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

function seedProject(): { project: Project; v1: string; a1: string } {
  const project = createEmptyProject();
  const videoTrackId = Object.values(project.tracks).find((t) => t.type === "video")!.id;
  const audioTrackId = Object.values(project.tracks).find((t) => t.type === "audio")!.id;
  const v = visualClip("v-1", videoTrackId, "video");
  const a = visualClip("a-1", audioTrackId, "audio");
  project.clips[v.id] = v;
  project.clips[a.id] = a;
  project.tracks[videoTrackId].clipIds.push(v.id);
  project.tracks[audioTrackId].clipIds.push(a.id);
  return { project, v1: v.id, a1: a.id };
}

function withProject<T>(project: Project, fn: () => T): T {
  const store = engineStore as unknown as {
    state: Project;
    dispatch: (command: never, opts?: { skipHistory?: boolean }) => void;
  };
  const prev = store.state;
  store.state = project;
  try {
    return fn();
  } finally {
    store.state = prev;
  }
}

// ---------------------------------------------------------------------------
// Target classification
// ---------------------------------------------------------------------------

test("only video/image clips are visual transition targets", () => {
  for (const type of ["video", "image"] as const) {
    assert.equal(isVisualTransitionTarget({ type }), true, type);
  }
  for (const type of ["audio", "text", "caption", "transition", "shape", "overlay", "colormatte", "adjustment", "motion-graphic"] as const) {
    assert.equal(isVisualTransitionTarget({ type }), false, type);
  }
  assert.equal(isVisualTransitionTarget(null), false);
  assert.equal(isVisualTransitionTarget(undefined), false);
});

test("target resolution prefers a visual selection over the playhead clip", () => {
  const audio = { type: "audio" } as Clip;
  const video = { type: "video" } as Clip;
  // Selected audio + playhead video → the VIDEO clip wins.
  assert.equal(resolveVisualTransitionTarget(audio, video), video);
  // Selected video wins even when the playhead is elsewhere.
  assert.equal(resolveVisualTransitionTarget(video, audio), video);
  // No visual clip anywhere → null (caller shows "Select a video clip").
  assert.equal(resolveVisualTransitionTarget(audio, audio), null);
  assert.equal(resolveVisualTransitionTarget(null, null), null);
});

// ---------------------------------------------------------------------------
// TS reducer guard
// ---------------------------------------------------------------------------

test("APPLY_TRANSITION on an audio clip is rejected", () => {
  const { project, a1 } = seedProject();
  withProject(project, () => {
    engineStore.dispatch(
      applyTransition(a1, null, "wipe", 500, {}, { placement: "OUT" }) as never,
      { skipHistory: true },
    );
    assert.deepEqual(
      Object.keys(engineStore.getState().transitions),
      [],
      "no video transition may be stored on an audio clip",
    );
  });
});

test("APPLY_TRANSITION on a video clip is stored", () => {
  const { project, v1 } = seedProject();
  withProject(project, () => {
    engineStore.dispatch(
      applyTransition(v1, null, "wipe", 500, {}, { placement: "OUT" }) as never,
      { skipHistory: true },
    );
    const stored = Object.values(engineStore.getState().transitions);
    assert.equal(stored.length, 1);
    assert.equal(stored[0].outgoingClipId, v1);
  });
});

// ---------------------------------------------------------------------------
// UPDATE_TRANSITION duration clamp (zero-duration source fix)
// ---------------------------------------------------------------------------

function seedOutTransition(): { project: Project; id: string } {
  const { project, v1 } = seedProject();
  return withProject(project, () => {
    engineStore.dispatch(
      applyTransition(v1, null, "wipe", 500, {}, { placement: "OUT" }) as never,
      { skipHistory: true },
    );
    const state = engineStore.getState();
    return { project: state, id: Object.keys(state.transitions)[0] };
  });
}

test("UPDATE_TRANSITION with durationMs 0 is rejected, never stored", () => {
  const { project, id } = seedOutTransition();
  withProject(project, () => {
    engineStore.dispatch(updateTransition(id, { durationMs: 0 }) as never, {
      skipHistory: true,
    });
    // Stored duration is untouched (500) — a zero duration must never reach
    // the native evaluator, which would report duration_ms=0 / zero handles.
    assert.equal(engineStore.getState().transitions[id].durationMs, 500);
  });
});

test("UPDATE_TRANSITION with sub-millisecond dust is rejected like zero", () => {
  const { project, id } = seedOutTransition();
  withProject(project, () => {
    // 0.004 ms formats as duration_ms=0.00 in native logs while taking the
    // nonzero path (Shortened, zero-width window) — unplayable either way.
    engineStore.dispatch(updateTransition(id, { durationMs: 0.004 }) as never, {
      skipHistory: true,
    });
    assert.equal(engineStore.getState().transitions[id].durationMs, 500);
  });
});

test("UPDATE_TRANSITION clamps an over-long duration and flags the warning", () => {
  const { project, id } = seedOutTransition();
  withProject(project, () => {
    // OUT edge on a 2000 ms clip: max representable is 2000.
    engineStore.dispatch(updateTransition(id, { durationMs: 5000 }) as never, {
      skipHistory: true,
    });
    const t = engineStore.getState().transitions[id];
    assert.equal(t.durationMs, 2000);
    assert.equal(t.handles.warning, true);
  });
});

test("UPDATE_TRANSITION without a duration change passes through", () => {
  const { project, id } = seedOutTransition();
  withProject(project, () => {
    engineStore.dispatch(updateTransition(id, { easing: "linear" }) as never, {
      skipHistory: true,
    });
    const t = engineStore.getState().transitions[id];
    assert.equal(t.easing, "linear");
    assert.equal(t.durationMs, 500);
  });
});

// ---------------------------------------------------------------------------
// Finite numerics (Phase 4)
// ---------------------------------------------------------------------------

test("finiteControlValue never returns NaN", () => {
  assert.equal(finiteControlValue({ raw: NaN, defaultValue: 100, min: 0, max: 200 }), 100);
  assert.equal(finiteControlValue({ raw: Infinity, defaultValue: 100 }), 100);
  assert.equal(finiteControlValue({ raw: undefined, defaultValue: undefined, min: 5 }), 5);
  assert.equal(finiteControlValue({ raw: undefined }), 0);
  assert.equal(finiteControlValue({ raw: 250, min: 0, max: 200 }), 200);
  assert.equal(finiteControlValue({ raw: -5, min: 0, max: 200 }), 0);
  assert.equal(finiteControlValue({ raw: 42, min: 0, max: 200 }), 42);
});

test("quick-adjustment fallback is the identity default, never 0", () => {
  // PREVIEW_FIX 4.2: a non-finite brightness value must resolve to 100
  // (identity), not 0 (crushed black). The handler guards the key first.
  for (const key of ["brightness", "contrast", "saturation"]) {
    assert.ok(isAdjustmentKey(key));
    assert.equal(ADJUSTMENT_DEFS[key].defaultValue, 100, key);
  }
  assert.equal(ADJUSTMENT_DEFS["blur"].defaultValue, 0);
  assert.equal(isAdjustmentKey("not-a-key"), false);
});
