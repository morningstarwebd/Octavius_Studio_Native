/**
 * Tests for the canonical TransitionOverlap model.
 *
 * Run with: node --import tsx --test tests/transitions/golden/transition-overlap-new.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  computeTransitionOverlap,
  type Easing,
  type TransitionOverlap,
} from "../../../src/features/editor/engine/transition-overlap";

// ── Helpers ──────────────────────────────────────────────────────

function assertApprox(
  actual: number,
  expected: number,
  tolerance: number,
  label: string,
) {
  const diff = Math.abs(actual - expected);
  assert.ok(
    diff <= tolerance,
    `${label}: expected ${expected}, got ${actual} (diff ${diff} > ${tolerance})`,
  );
}

/** Compute linear progress manually using renderWindow (for testing) */
function linearProgress(overlap: TransitionOverlap, time: number): number {
  if (overlap.renderWindow.status === "unrenderable") return 0;
  const raw = (time - overlap.renderWindow.start) / overlap.renderWindow.duration;
  return Math.max(0, Math.min(1, raw));
}

/** Compute eased progress manually using renderWindow (for testing) */
function easedProgress(overlap: TransitionOverlap, time: number, easing: Easing): number {
  const raw = linearProgress(overlap, time);
  switch (easing) {
    case "ease-in": return raw * raw;
    case "ease-out": return 1 - (1 - raw) * (1 - raw);
    case "ease-in-out": return 3 * raw * raw - 2 * raw * raw * raw;
    case "ease-in-out-cubic":
      return raw < 0.5
        ? 4 * raw * raw * raw
        : 1 - Math.pow(-2 * raw + 2, 3) / 2;
    default: return raw;
  }
}

// ── Test fixtures ────────────────────────────────────────────────

interface ClipFixture {
  id: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  details: Record<string, unknown>;
}

function makeClip(
  id: string,
  displayFrom: number,
  displayTo: number,
  trimFromMs: number,
  trimToMs: number,
  playbackRate: number = 1,
): ClipFixture {
  return {
    id,
    display: { from: displayFrom, to: displayTo },
    trim: { from: trimFromMs, to: trimToMs },
    details: { playbackRate },
  };
}

// ── Alignment Tests ──────────────────────────────────────────────

describe("Alignment", () => {
  const outgoing = makeClip("A", 0, 5000, 0, 8000);
  const incoming = makeClip("B", 5000, 10000, 2000, 12000);

  test("center alignment: presentation window centered on cut", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(overlap.presentationWindow.start, 4500, 1, "presentationWindow.start");
    assertApprox(overlap.presentationWindow.end, 5500, 1, "presentationWindow.end");
    assertApprox(overlap.cut, 5000, 1, "cut");
    assertApprox(overlap.renderWindow.duration, 1000, 1, "renderWindow.duration");
    assert.equal(overlap.renderWindow.status, "renderable");
  });

  test("start alignment: presentation window starts at cut", () => {
    const overlap = computeTransitionOverlap("start", 1000, 5000, outgoing, incoming);
    assertApprox(overlap.presentationWindow.start, 5000, 1, "presentationWindow.start");
    assertApprox(overlap.presentationWindow.end, 6000, 1, "presentationWindow.end");
    assertApprox(overlap.cut, 5000, 1, "cut");
  });

  test("end alignment: presentation window ends at cut", () => {
    const overlap = computeTransitionOverlap("end", 1000, 5000, outgoing, incoming);
    assertApprox(overlap.presentationWindow.start, 4000, 1, "presentationWindow.start");
    assertApprox(overlap.presentationWindow.end, 5000, 1, "presentationWindow.end");
    assertApprox(overlap.cut, 5000, 1, "cut");
  });
});

// ── Progress Tests ───────────────────────────────────────────────

describe("Progress", () => {
  const outgoing = makeClip("A", 0, 5000, 0, 8000);
  const incoming = makeClip("B", 5000, 10000, 2000, 12000);

  test("linear progress at start of render window", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(linearProgress(overlap, 4500), 0, 0.01, "progress at render start");
  });

  test("linear progress at cut point", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(linearProgress(overlap, 5000), 0.5, 0.01, "progress at cut");
  });

  test("linear progress at end of render window", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(linearProgress(overlap, 5500), 1.0, 0.01, "progress at render end");
  });

  test("linear progress before render window", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(linearProgress(overlap, 3000), 0, 0.01, "progress before render");
  });

  test("linear progress after render window", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(linearProgress(overlap, 7000), 1.0, 0.01, "progress after render");
  });
});

// ── Easing Tests ─────────────────────────────────────────────────

describe("Easing", () => {
  const outgoing = makeClip("A", 0, 5000, 0, 8000);
  const incoming = makeClip("B", 5000, 10000, 2000, 12000);

  test("linear easing at midpoint", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(easedProgress(overlap, 5000, "linear"), 0.5, 0.01, "linear midpoint");
  });

  test("ease-in easing at midpoint (should be < 0.5)", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    const eased = easedProgress(overlap, 5000, "ease-in");
    assert.ok(eased < 0.5, `ease-in midpoint should be < 0.5, got ${eased}`);
    assertApprox(eased, 0.25, 0.01, "ease-in midpoint");
  });

  test("ease-out easing at midpoint (should be > 0.5)", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    const eased = easedProgress(overlap, 5000, "ease-out");
    assert.ok(eased > 0.5, `ease-out midpoint should be > 0.5, got ${eased}`);
    assertApprox(eased, 0.75, 0.01, "ease-out midpoint");
  });

  test("ease-in-out easing at midpoint", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(easedProgress(overlap, 5000, "ease-in-out"), 0.5, 0.01, "ease-in-out midpoint");
  });

  test("ease-in-out-cubic easing at midpoint", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assertApprox(easedProgress(overlap, 5000, "ease-in-out-cubic"), 0.5, 0.01, "ease-in-out-cubic midpoint");
  });
});

// ── Handle Computation Tests ─────────────────────────────────────

describe("Handles", () => {
  test("sufficient handles: renderable", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assertApprox(overlap.renderWindow.duration, 1000, 1, "duration = requested");
    assert.equal(overlap.renderWindow.status, "renderable");
    assert.ok(overlap.handles.left >= 1000, "left handle sufficient");
    assert.ok(overlap.handles.right >= 1000, "right handle sufficient");
  });

  test("insufficient outgoing handle: shortened", () => {
    const outgoing = makeClip("A", 0, 3000, 0, 3500);
    const incoming = makeClip("B", 3000, 10000, 2000, 7000);
    const overlap = computeTransitionOverlap("center", 1000, 3000, outgoing, incoming);

    assert.ok(overlap.renderWindow.duration < 1000, `duration should be clipped, got ${overlap.renderWindow.duration}`);
    assert.equal(overlap.renderWindow.status, "shortened");
    assert.ok(overlap.handles.left < 1000, "left handle less than requested");
  });

  test("insufficient incoming handle: shortened", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 3000, 7000);
    const overlap = computeTransitionOverlap("center", 5000, 5000, outgoing, incoming);

    assert.ok(overlap.renderWindow.duration < 5000, `duration should be clipped, got ${overlap.renderWindow.duration}`);
    assert.equal(overlap.renderWindow.status, "shortened");
    assert.ok(overlap.handles.right < 5000, "right handle less than requested");
  });

  test("handles are clamped to requested duration", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 10000);
    const incoming = makeClip("B", 5000, 10000, 5000, 15000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assert.ok(overlap.handles.left <= 1000, "left handle clamped");
    assert.ok(overlap.handles.right <= 1000, "right handle clamped");
  });

  test("both handles insufficient: uses smallest", () => {
    const outgoing = makeClip("A", 0, 3000, 0, 3300);
    const incoming = makeClip("B", 3000, 10000, 2100, 9000);
    const overlap = computeTransitionOverlap("center", 1000, 3000, outgoing, incoming);

    assertApprox(overlap.renderWindow.duration, 300, 1, "duration = min of handles");
    assertApprox(overlap.handles.left, 300, 1, "left handle = 300");
    assert.equal(overlap.renderWindow.status, "shortened");
  });
});

// ── Speed Tests ──────────────────────────────────────────────────

describe("Playback Rate", () => {
  test("0.5x playback: source time advances slower", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000, 0.5);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000, 0.5);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assertApprox(overlap.handles.left, 1000, 1, "0.5x left handle clamped");
    assertApprox(overlap.handles.right, 1000, 1, "0.5x right handle clamped");
    assertApprox(overlap.renderWindow.duration, 1000, 1, "duration clamped to requested");
  });

  test("0.5x playback with short requested: handle shows true value", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000, 0.5);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000, 0.5);
    const overlap = computeTransitionOverlap("center", 2000, 5000, outgoing, incoming);

    assert.ok(overlap.handles.left >= 2000, "0.5x left handle >= requested");
    assert.ok(overlap.handles.right >= 2000, "0.5x right handle >= requested");
    assertApprox(overlap.renderWindow.duration, 2000, 1, "duration = requested");
  });

  test("2x playback: source time advances faster", () => {
    const outgoing = makeClip("A", 0, 3000, 0, 8000, 2);
    const incoming = makeClip("B", 3000, 6000, 2000, 8000, 2);
    const overlap = computeTransitionOverlap("center", 1000, 3000, outgoing, incoming);

    assertApprox(overlap.handles.left, 1000, 1, "2x left handle clamped");
    assertApprox(overlap.handles.right, 1000, 1, "2x right handle clamped");
  });

  test("2x playback with short requested: handle shows true value", () => {
    const outgoing = makeClip("A", 0, 3000, 0, 8000, 2);
    const incoming = makeClip("B", 3000, 6000, 2000, 8000, 2);
    const overlap = computeTransitionOverlap("center", 500, 3000, outgoing, incoming);

    assert.ok(overlap.handles.left <= 1000, "2x left handle <= source available");
    assert.ok(overlap.handles.right <= 1000, "2x right handle <= source available");
    assertApprox(overlap.renderWindow.duration, 500, 1, "duration = requested");
  });

  test("0.5x with tight handles: duration clipped correctly", () => {
    const outgoing = makeClip("A", 0, 2000, 0, 2500, 0.5);
    const incoming = makeClip("B", 2000, 10000, 2000, 8000, 0.5);
    const overlap = computeTransitionOverlap("center", 5000, 2000, outgoing, incoming);

    assert.ok(overlap.handles.left <= 3000, "left handle computed correctly");
    assert.ok(overlap.renderWindow.duration <= 5000, "duration clamped to requested");
  });
});

// ── isActive Tests ───────────────────────────────────────────────

describe("isActive", () => {
  const outgoing = makeClip("A", 0, 5000, 0, 8000);
  const incoming = makeClip("B", 5000, 10000, 2000, 12000);

  test("time within presentation window", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assert.ok(overlap.isActive(5000), "cut point active");
    assert.ok(overlap.isActive(4500), "start active");
    assert.ok(overlap.isActive(5500), "end active");
  });

  test("time outside presentation window", () => {
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);
    assert.ok(!overlap.isActive(3000), "before not active");
    assert.ok(!overlap.isActive(7000), "after not active");
  });
});

// ── Immutability Tests ───────────────────────────────────────────

describe("Immutability", () => {
  test("overlap object is frozen", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assert.ok(Object.isFrozen(overlap), "overlap is frozen");
  });

  test("handles object is frozen", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assert.ok(Object.isFrozen(overlap.handles), "handles is frozen");
  });

  test("presentationWindow is frozen", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assert.ok(Object.isFrozen(overlap.presentationWindow), "presentationWindow is frozen");
  });

  test("renderWindow is frozen", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assert.ok(Object.isFrozen(overlap.renderWindow), "renderWindow is frozen");
  });
});

// ── Dual Window Tests ────────────────────────────────────────────

describe("Dual Window", () => {
  test("sufficient handles: both windows identical", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assertApprox(overlap.presentationWindow.start, overlap.renderWindow.start, 1, "windows align start");
    assertApprox(overlap.presentationWindow.end, overlap.renderWindow.end, 1, "windows align end");
    assert.equal(overlap.renderWindow.status, "renderable");
  });

  test("insufficient handles: presentation window full, render window shortened", () => {
    const outgoing = makeClip("A", 0, 3000, 0, 3300); // 300ms handle
    const incoming = makeClip("B", 3000, 10000, 2100, 9000); // 2100ms handle
    const overlap = computeTransitionOverlap("center", 1000, 3000, outgoing, incoming);

    // Presentation window is full requested duration
    assertApprox(overlap.presentationWindow.start, 2500, 1, "presentation start = full");
    assertApprox(overlap.presentationWindow.end, 3500, 1, "presentation end = full");

    // Render window is shortened
    assert.equal(overlap.renderWindow.status, "shortened");
    assert.ok(overlap.renderWindow.duration < 1000, "render duration < requested");
  });

  test("zero handles: presentation window full, render window uses display duration fallback", () => {
    // Both clips have no media beyond the cut
    // outgoing: trim.to = 5s = sourceVisibleEnd → 0 handle
    // incoming: trim.from = 0 → 0 handle
    // With center alignment, effective handles fall back to clipDisplayDurationMs
    const outgoing = makeClip("A", 0, 5000, 0, 5000);
    const incoming = makeClip("B", 5000, 10000, 0, 5000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    // Presentation window is full requested duration
    assertApprox(overlap.presentationWindow.start, 4500, 1, "presentation start = full");
    assertApprox(overlap.presentationWindow.end, 5500, 1, "presentation end = full");

    // Render window is renderable (uses display duration as fallback for center alignment)
    assert.equal(overlap.renderWindow.status, "renderable");
    assert.equal(overlap.renderWindow.duration, 1000);

    // isActive still works (uses presentationWindow)
    assert.ok(overlap.isActive(5000), "isActive at cut point");
    assert.ok(overlap.isActive(4500), "isActive at presentation start");
    assert.ok(overlap.isActive(5500), "isActive at presentation end");
  });

  test("progress returns valid value for zero-handle transitions (center fallback)", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 5000);
    const incoming = makeClip("B", 5000, 10000, 0, 5000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    // Progress is valid (renderable with display duration fallback)
    assert.equal(overlap.renderWindow.status, "renderable");
    const progress = linearProgress(overlap, 5000);
    assert.ok(progress >= 0 && progress <= 1, `progress = ${progress} (should be 0..1)`);
  });
});

// ── Edge Cases ───────────────────────────────────────────────────

describe("Edge Cases", () => {
  test("zero duration transition", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 0, 5000, outgoing, incoming);

    assertApprox(overlap.renderWindow.duration, 0, 1, "zero duration");
    assertApprox(overlap.presentationWindow.start, 5000, 1, "zero duration start = cut");
    assertApprox(overlap.presentationWindow.end, 5000, 1, "zero duration end = cut");
  });

  test("very short transition (1 frame at 60fps)", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 16.67, 5000, outgoing, incoming);

    assert.ok(overlap.renderWindow.duration > 0, "1-frame duration > 0");
    assert.ok(overlap.isActive(5000), "isActive at cut point");
  });

  test("very long transition (10s)", () => {
    const outgoing = makeClip("A", 0, 15000, 0, 25000);
    const incoming = makeClip("B", 15000, 30000, 15000, 35000);
    const overlap = computeTransitionOverlap("center", 10000, 15000, outgoing, incoming);

    assertApprox(overlap.renderWindow.duration, 10000, 1, "10s duration");
    assert.ok(overlap.isActive(15000), "isActive at cut point");
  });

  test("requestedDuration preserved", () => {
    const outgoing = makeClip("A", 0, 5000, 0, 8000);
    const incoming = makeClip("B", 5000, 10000, 2000, 12000);
    const overlap = computeTransitionOverlap("center", 1000, 5000, outgoing, incoming);

    assertApprox(overlap.requestedDuration, 1000, 1, "requestedDuration preserved");
  });
});
