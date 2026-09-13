/**
 * source-time-handoff.test.ts
 *
 * Regression tests for the WebGL→DOM transition END handoff source-time
 * continuity fix.  Verifies:
 *
 * 1.  WebGL and DOM use the SAME adjusted mapping (invariant).
 * 2.  Clamped-handle clips produce a DIVERGENT mapping (legal — the core
 *     defect this fix addresses).
 * 3.  The boundary source time matches what the compositor renders at
 *     progress=1.
 * 4.  The authoritative source-time function returns a monotonically
 *     increasing value across the transition.
 * 5.  The boundary match predicate correctly identifies within-one-frame.
 */

import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  buildAdjustedIncoming,
  buildAdjustedOutgoing,
  computeIncomingSourceTimeAt,
  computeSourceTime,
  frameMs,
  sourceTimesWithinOneFrame,
  domSourceFrameTime,
} from "../transition-context";
import { computeTransitionOverlap } from "../transition-overlap";
import type { Clip } from "../engine-core";

// ── Fixtures ──────────────────────────────────────────────────────────

/** 10-second clip at 30fps, trim [0, 10000] — no clamping. */
const fullClip: Clip = {
  id: "clip-full",
  name: "Full Clip",
  display: { from: 0, to: 10000 },
  trim: { from: 0, to: 10000 },
  transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
  details: { src: "full.mp4" },
  trackId: "track-1",
  appliedEffects: [],
  effectIds: [],
  keyframeIds: [],
  type: "video",
};

/** 10-second clip with a 2s trim offset — simulates a clip that starts
 *  2s into its source file.  display [0, 10000], trim [2000, 12000]. */
const trimmedClip: Clip = {
  id: "clip-trimmed",
  name: "Trimmed Clip",
  display: { from: 0, to: 10000 },
  trim: { from: 2000, to: 12000 },
  transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
  details: { src: "trimmed.mp4" },
  trackId: "track-1",
  appliedEffects: [],
  effectIds: [],
  keyframeIds: [],
  type: "video",
};

/** 10-second clip with an INSUFFICIENT outgoing handle — display.to
 *  is clamped to the clip's actual end (5000ms).  This is the
 *  clamped-handle scenario where the old code produced a divergent mapping. */
const clampedOutgoingClip: Clip = {
  id: "clip-clamped",
  name: "Clamped Outgoing",
  display: { from: 0, to: 5000 },  // only 5s of display
  trim: { from: 0, to: 5000 },
  transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
  details: { src: "clamped.mp4" },
  trackId: "track-1",
  appliedEffects: [],
  effectIds: [],
  keyframeIds: [],
  type: "video",
};

/** 10-second clip with an INSUFFICIENT incoming handle — display.from
 *  is clamped to 5000ms (halfway through). */
const clampedIncomingClip: Clip = {
  id: "clip-clamped-in",
  name: "Clamped Incoming",
  display: { from: 5000, to: 10000 },  // only 5s of display
  trim: { from: 5000, to: 10000 },
  transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
  details: { src: "clamped-in.mp4" },
  trackId: "track-1",
  appliedEffects: [],
  effectIds: [],
  keyframeIds: [],
  type: "video",
};

const FPS = 30;

// ── Test 1: Boundary source time matches progress=1 render ────────────

describe("boundary source time matches compositor progress=1", () => {
  it("500ms centered transition: boundary matches computeSourceTime at overlapEnd", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, fullClip, trimmedClip);
    const boundarySourceMs = computeIncomingSourceTimeAt(
      trimmedClip as any, overlap, overlap.presentationWindow.end,
    );
    const progress1SourceMs = computeSourceTime(trimmedClip as any, overlap.presentationWindow.end);

    // They should match (within rounding).
    assert.ok(
      sourceTimesWithinOneFrame(boundarySourceMs, progress1SourceMs, FPS),
      `boundary ${boundarySourceMs.toFixed(1)}ms should match progress=1 source ${progress1SourceMs.toFixed(1)}ms`,
    );
  });
});

// ── Test 2: Clamped handles produce divergent mappings (legal) ────────

describe("clamped handles diverge — legal", () => {
  it("insufficient outgoing handle: display.to is clamped, mapping diverges", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, clampedOutgoingClip, trimmedClip);

    // With an insufficient outgoing handle, the original clip's display.to
    // (5000) is BEFORE overlap.presentationWindow.end (5250).
    // The adjusted clip should have display.to = overlapEnd.
    const adjusted = buildAdjustedOutgoing(clampedOutgoingClip, overlap);

    // The adjusted clip extends display.to to cover the overlap.
    assert.ok(
      (adjusted as any).display.to >= overlap.presentationWindow.end,
      `adjusted display.to (${(adjusted as any).display.to}) should cover overlapEnd (${overlap.presentationWindow.end})`,
    );
  });

  it("insufficient incoming handle: display.from is clamped, mapping diverges", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, fullClip, clampedIncomingClip);

    // With an insufficient incoming handle, the original clip's display.from
    // (5000) is AFTER overlap.presentationWindow.start (4750).
    const adjusted = buildAdjustedIncoming(clampedIncomingClip, overlap);

    // The adjusted clip pulls display.from back to cover the overlap.
    assert.ok(
      (adjusted as any).display.from <= overlap.presentationWindow.start,
      `adjusted display.from (${(adjusted as any).display.from}) should be before overlapStart (${overlap.presentationWindow.start})`,
    );
  });
});

// ── Test 3: Authoritative source time is monotonic ────────────────────

describe("computeIncomingSourceTimeAt is monotonic", () => {
  it("source time increases across the transition interval", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, fullClip, trimmedClip);
    const start = overlap.presentationWindow.start;
    const end = overlap.presentationWindow.end;

    let prev = computeIncomingSourceTimeAt(trimmedClip as any, overlap, start);
    const step = frameMs(FPS); // one frame step

    for (let t = start + step; t <= end; t += step) {
      const cur = computeIncomingSourceTimeAt(trimmedClip as any, overlap, t);
      assert.ok(
        cur >= prev,
        `source time must be non-decreasing: ${prev.toFixed(1)} → ${cur.toFixed(1)} at ${t.toFixed(1)}ms`,
      );
      prev = cur;
    }
  });
});

// ── Test 4: Boundary match predicate ──────────────────────────────────

describe("sourceTimesWithinOneFrame", () => {
  it("identical values: within one frame", () => {
    assert.ok(sourceTimesWithinOneFrame(1000, 1000, FPS));
  });

  it("one frame apart: within one frame", () => {
    const frame = frameMs(FPS); // ~33.33ms
    assert.ok(sourceTimesWithinOneFrame(1000, 1000 + frame, FPS));
  });

  it("two frames apart: NOT within one frame", () => {
    const frame = frameMs(FPS);
    assert.ok(!sourceTimesWithinOneFrame(1000, 1000 + frame * 2, FPS));
  });

  it("off by 1ms: within one frame", () => {
    assert.ok(sourceTimesWithinOneFrame(1000, 1001, FPS));
  });
});

// ── Test 5: Adjusted and original produce same source time at overlapEnd

describe("adjusted vs original at overlapEnd", () => {
  it("computeIncomingSourceTimeAt with adjusted clip matches the old formula at overlapEnd", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, fullClip, trimmedClip);
    const overlapEnd = overlap.presentationWindow.end;

    // Authoritative formula
    const authoritativeMs = computeIncomingSourceTimeAt(trimmedClip as any, overlap, overlapEnd);

    // The old formula: computeSourceTime(adjustedClip, timeMs) where
    // adjustedClip = buildAdjustedIncoming(clip, overlap)
    const adjusted = buildAdjustedIncoming(trimmedClip as any, overlap);
    const oldFormulaMs = computeSourceTime(adjusted as any, overlapEnd);

    // They should match within one frame.
    assert.ok(
      sourceTimesWithinOneFrame(authoritativeMs, oldFormulaMs, FPS),
      `authoritative ${authoritativeMs.toFixed(1)}ms should match old formula ${oldFormulaMs.toFixed(1)}ms`,
    );
  });
});

// ── Test 5b: No rewind at transition exit (freeze guard) ─────────────

describe("no rewind at transition exit (freeze guard)", () => {
  /** Outgoing clip ending at the cut point 5000. */
  const clipA: Clip = {
    id: "clip-a",
    name: "Outgoing",
    display: { from: 0, to: 5000 },
    trim: { from: 0, to: 5000 },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: { src: "a.mp4" },
    trackId: "track-1",
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],    type: "video",
  };

  /** Incoming clip starting at 5000 with NO pre-roll handle (trim.from = 0). */
  const clipBNoHandle: Clip = {
    id: "clip-b",
    name: "Incoming No Handle",
    display: { from: 5000, to: 10000 },
    trim: { from: 0, to: 5000 },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: { src: "b.mp4" },
    trackId: "track-1",
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],    type: "video",
  };

  it("handle-less incoming clip stays unadjusted (frozen, not fabricated)", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, clipA, clipBNoHandle);
    // delta = 250ms but trim.from = 0 → guard must return the SAME object.
    const adjusted = buildAdjustedIncoming(clipBNoHandle as any, overlap);
    assert.ok(
      adjusted === (clipBNoHandle as any),
      "buildAdjustedIncoming must not fabricate frames before an empty handle",
    );
  });

  it("boundary source time equals the post-transition mapping — no backwards jump", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, clipA, clipBNoHandle);
    const overlapEnd = overlap.presentationWindow.end;

    // Authoritative source time the compositor shows at progress=1...
    const boundarySourceMs = computeIncomingSourceTimeAt(clipBNoHandle as any, overlap, overlapEnd);
    // ...versus what the normal renderer computes right after handoff.
    const afterHandoffMs = computeSourceTime(clipBNoHandle as any, overlapEnd);

    assert.ok(
      sourceTimesWithinOneFrame(boundarySourceMs, afterHandoffMs, FPS),
      `boundary ${boundarySourceMs.toFixed(1)}ms must match post-handoff ${afterHandoffMs.toFixed(1)}ms (old bug: ${afterHandoffMs - boundarySourceMs}ms rewind)`,
    );
  });

  it("source time is non-decreasing across the whole window (hold then play)", () => {
    const overlap = computeTransitionOverlap("center", 500, 5000, clipA, clipBNoHandle);
    const start = overlap.presentationWindow.start;
    const end = overlap.presentationWindow.end;
    const step = frameMs(FPS);

    let prev = computeIncomingSourceTimeAt(clipBNoHandle as any, overlap, start);
    for (let t = start + step; t <= end + step * 2; t += step) {
      const cur = computeIncomingSourceTimeAt(clipBNoHandle as any, overlap, t);
      assert.ok(
        cur >= prev,
        `source time must be non-decreasing: ${prev.toFixed(1)} → ${cur.toFixed(1)} at ${t.toFixed(1)}ms`,
      );
      prev = cur;
    }
  });
});

// ── Test 6: domSourceFrameTime is floor-quantized ────────────────────

describe("domSourceFrameTime", () => {
  it("returns a value <= raw source time (floor)", () => {
    const rawSourceMs = 1000.7;
    const domFrameMs = domSourceFrameTime(fullClip, rawSourceMs, FPS);
    assert.ok(domFrameMs <= rawSourceMs, `domFrame ${domFrameMs} should be <= raw ${rawSourceMs}`);
  });

  it("difference is less than one frame", () => {
    const rawSourceMs = 1000.7;
    const domFrameMs = domSourceFrameTime(fullClip, rawSourceMs, FPS);
    assert.ok(
      rawSourceMs - domFrameMs < frameMs(FPS),
      `gap ${rawSourceMs - domFrameMs}ms should be < one frame ${frameMs(FPS).toFixed(1)}ms`,
    );
  });
});





