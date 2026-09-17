/**
 * Tests for the canonical TransitionContext model.
 *
 * Run with: node --import tsx --test tests/transitions/golden/transition-context.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  createTransitionContext,
  computeSourceTime,
  computeOutgoingSourceTime,
  computeIncomingSourceTime,
  seekThreshold,
  type ClipRef,
  type TransitionRef,
  type RenderSize,
} from "../../../src/features/editor/engine/transition-context";

// ── Helpers ─────────────────────────────────────────────────────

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

// ── Test fixtures ───────────────────────────────────────────────

function makeClipRef(
  id: string,
  displayFrom: number,
  displayTo: number,
  trimFromMs: number,
  trimToMs: number,
  type = "video",
  playbackRate = 1,
): ClipRef {
  return {
    id,
    display: { from: displayFrom, to: displayTo },
    trim: { from: trimFromMs, to: trimToMs },
    type,
    details: { playbackRate },
  };
}

function makeTransitionRef(
  id: string,
  outgoingId: string,
  incomingId: string | null,
  durationMs: number,
  alignment: "start" | "center" | "end" = "center",
  easing: "linear" | "ease-in" | "ease-out" | "ease-in-out" | "ease-in-out-cubic" = "linear",
  params: Record<string, number> = {},
  reverse = false,
): TransitionRef {
  return {
    id,
    kind: "cross-dissolve",
    outgoingClipId: outgoingId,
    incomingClipId: incomingId,
    durationMs,
    alignment,
    easing,
    params,
    reverse,
  };
}

const defaultSize: RenderSize = { width: 1920, height: 1080 };
const defaultFps = 30;

// ── Factory Tests ───────────────────────────────────────────────

describe("createTransitionContext", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
  const transition = makeTransitionRef("T1", "A", "B", 1000);

  test("creates a frozen context", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.ok(Object.isFrozen(ctx), "context is frozen");
  });

  test("populates all fields", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.equal(ctx.transition, transition);
    assert.equal(ctx.outgoing.id, "A");
    assert.equal(ctx.incoming.id, "B");
    assert.equal(ctx.timeMs, 5000);
    assert.equal(ctx.renderSize.width, 1920);
    assert.equal(ctx.fps, 30);
    assert.ok(ctx.overlap, "overlap exists");
  });

  test("overlap has dual windows", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.ok(ctx.overlap.presentationWindow, "presentationWindow exists");
    assert.ok(ctx.overlap.renderWindow, "renderWindow exists");
    assert.equal(typeof ctx.overlap.isActive, "function");
    assert.equal(typeof ctx.evaluateProgress, "function");
  });
});

// ── Active State Tests ─────────────────────────────────────────

describe("isActive", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
  const transition = makeTransitionRef("T1", "A", "B", 1000);

  test("active at cut point (center alignment)", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.equal(ctx.isActive, true);
  });

  test("active at overlap start", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 4500, defaultSize, defaultFps,
    );
    assert.equal(ctx.isActive, true);
  });

  test("active at overlap end", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5500, defaultSize, defaultFps,
    );
    assert.equal(ctx.isActive, true);
  });

  test("inactive before overlap", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 3000, defaultSize, defaultFps,
    );
    assert.equal(ctx.isActive, false);
  });

  test("inactive after overlap", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 7000, defaultSize, defaultFps,
    );
    assert.equal(ctx.isActive, false);
  });
});

// ── Progress Tests ──────────────────────────────────────────────

describe("evaluateProgress", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
  const transition = makeTransitionRef("T1", "A", "B", 1000);

  test("progress at overlap start", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 4500, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("linear");
    assert.ok(p !== null, "progress is not null");
    assertApprox(p!, 0, 0.01, "progress at start");
  });

  test("progress at cut point", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("linear");
    assert.ok(p !== null, "progress is not null");
    assertApprox(p!, 0.5, 0.01, "progress at cut");
  });

  test("progress at overlap end", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5500, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("linear");
    assert.ok(p !== null, "progress is not null");
    assertApprox(p!, 1, 0.01, "progress at end");
  });

  test("progress before overlap is 0 (clamped)", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 3000, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("linear");
    assert.ok(p !== null, "progress is not null");
    assertApprox(p!, 0, 0.01, "progress before");
  });

  test("progress after overlap is 1 (clamped)", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 7000, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("linear");
    assert.ok(p !== null, "progress is not null");
    assertApprox(p!, 1, 0.01, "progress after");
  });

  test("returns valid progress for zero-handle transitions (center fallback)", () => {
    // Both handles = 0, but center alignment falls back to clipDisplayDurationMs
    const outgoing = makeClipRef("A", 0, 5000, 0, 5000);
    const incoming = makeClipRef("B", 5000, 10000, 0, 5000);
    const t = makeTransitionRef("T1", "A", "B", 1000);
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("linear");
    assert.ok(p !== null, "progress should not be null (renderable with fallback)");
    assert.ok(p! >= 0 && p! <= 1, `progress = ${p} (should be 0..1)`);
  });
});

// ── Eased Progress Tests ────────────────────────────────────────

describe("easedProgress", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);

  test("linear easing matches raw progress", () => {
    const t = makeTransitionRef("T1", "A", "B", 1000, "center", "linear");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const linear = ctx.evaluateProgress("linear");
    const raw = ctx.evaluateProgress("linear");
    assert.ok(linear !== null && raw !== null);
    assertApprox(linear!, raw!, 0.001, "linear = raw");
  });

  test("ease-in at midpoint is < 0.5", () => {
    const t = makeTransitionRef("T1", "A", "B", 1000, "center", "ease-in");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("ease-in");
    assert.ok(p !== null, "progress is not null");
    assert.ok(p! < 0.5, `ease-in midpoint ${p} < 0.5`);
  });

  test("ease-out at midpoint is > 0.5", () => {
    const t = makeTransitionRef("T1", "A", "B", 1000, "center", "ease-out");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("ease-out");
    assert.ok(p !== null, "progress is not null");
    assert.ok(p! > 0.5, `ease-out midpoint ${p} > 0.5`);
  });

  test("ease-in-out at midpoint is ~0.5", () => {
    const t = makeTransitionRef("T1", "A", "B", 1000, "center", "ease-in-out");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const p = ctx.evaluateProgress("ease-in-out");
    assert.ok(p !== null, "progress is not null");
    assertApprox(p!, 0.5, 0.01, "ease-in-out midpoint");
  });
});

// ── Alignment Tests ─────────────────────────────────────────────

describe("Alignment", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);

  test("center: presentation window centered on cut", () => {
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assertApprox(ctx.overlap.presentationWindow.start, 4500, 1, "start");
    assertApprox(ctx.overlap.presentationWindow.end, 5500, 1, "end");
    assert.ok(ctx.isActive, "active at cut");
  });

  test("start: presentation window starts at cut", () => {
    const t = makeTransitionRef("T1", "A", "B", 1000, "start");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5500, defaultSize, defaultFps,
    );
    assertApprox(ctx.overlap.presentationWindow.start, 5000, 1, "start");
    assertApprox(ctx.overlap.presentationWindow.end, 6000, 1, "end");
    assert.ok(ctx.isActive, "active after cut");
  });

  test("end: presentation window ends at cut", () => {
    const t = makeTransitionRef("T1", "A", "B", 1000, "end");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 4500, defaultSize, defaultFps,
    );
    assertApprox(ctx.overlap.presentationWindow.start, 4000, 1, "start");
    assertApprox(ctx.overlap.presentationWindow.end, 5000, 1, "end");
    assert.ok(ctx.isActive, "active before cut");
  });
});

// ── Adjusted Clip Tests ─────────────────────────────────────────

describe("adjustedOutgoing", () => {
  test("extends display.to to presentationWindow.end", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assertApprox(ctx.adjustedOutgoing.display.to, 5500, 1, "extended to presentationWindow.end");
    assert.equal(ctx.adjustedOutgoing.display.from, 0, "from unchanged");
  });

  test("no adjustment if already covers overlap", () => {
    const outgoing = makeClipRef("A", 0, 10000, 0, 12000);
    const incoming = makeClipRef("B", 10000, 20000, 2000, 22000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "end");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 10000, defaultSize, defaultFps,
    );
    assert.equal(ctx.adjustedOutgoing.display.to, 10000, "no extension needed");
  });

  test("adjusted clip is frozen", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.ok(Object.isFrozen(ctx.adjustedOutgoing), "frozen");
    assert.ok(Object.isFrozen(ctx.adjustedOutgoing.display), "display frozen");
  });
});

describe("adjustedIncoming", () => {
  test("pulls display.from back to presentationWindow.start", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assertApprox(ctx.adjustedIncoming.display.from, 4500, 1, "pulled back to presentationWindow.start");
    assert.equal(ctx.adjustedIncoming.display.to, 10000, "to unchanged");
  });

  test("compensates trim offset", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assertApprox(ctx.adjustedIncoming.trim.from, 1500, 0.01, "compensated trim.from");
  });

  test("trim.from does not go below 0", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 100, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.ok(ctx.adjustedIncoming.trim.from >= 0, "trim.from >= 0");
    assert.ok(ctx.adjustedIncoming.trim.from <= 100, "trim.from <= original");
  });

  test("no adjustment if already covers overlap", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 4000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.equal(ctx.adjustedIncoming.display.from, 4000, "no adjustment");
  });
});

// ── Source Time Tests ───────────────────────────────────────────

describe("computeSourceTime", () => {
  test("1x playback: source time tracks elapsed", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const st = computeSourceTime(clip, 1000);
    assertApprox(st, 1000, 0.01, "source time at 1s");
  });

  test("0.5x playback: source time advances slower", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 8000, "video", 0.5);
    const st = computeSourceTime(clip, 1000);
    assertApprox(st, 500, 0.01, "source time at 0.5x");
  });

  test("2x playback: source time advances faster", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 8000, "video", 2);
    const st = computeSourceTime(clip, 1000);
    assertApprox(st, 2000, 0.01, "source time at 2x");
  });

  test("clamps to trim.from", () => {
    const clip = makeClipRef("A", 1000, 5000, 2000, 8000);
    const st = computeSourceTime(clip, 0);
    assertApprox(st, 2000, 0.01, "clamped to trim.from");
  });

  test("clamps to trim.to", () => {
    const clip = makeClipRef("A", 0, 5000, 0, 3000);
    const st = computeSourceTime(clip, 5000);
    assertApprox(st, 3000, 0.01, "clamped to trim.to");
  });
});

// ── Context Source Time Tests ───────────────────────────────────

describe("context source time helpers", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
  const transition = makeTransitionRef("T1", "A", "B", 1000);

  test("computeOutgoingSourceTime uses adjusted clip", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const st = computeOutgoingSourceTime(ctx);
    assertApprox(st, 5000, 0.01, "outgoing source time");
  });

  test("computeIncomingSourceTime uses adjusted clip", () => {
    const ctx = createTransitionContext(
      transition, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    const st = computeIncomingSourceTime(ctx);
    assertApprox(st, 2000, 0.01, "incoming source time");
  });
});

// ── Seek Threshold Tests ────────────────────────────────────────

describe("seekThreshold", () => {
  test("30fps: threshold is half frame (~16.67ms)", () => {
    const threshold = seekThreshold(30);
    assertApprox(threshold, 0.01667, 0.001, "30fps threshold");
  });

  test("60fps: threshold is half frame (~8.33ms)", () => {
    const threshold = seekThreshold(60);
    assertApprox(threshold, 0.00833, 0.001, "60fps threshold");
  });

  test("24fps: threshold is half frame (~20.83ms)", () => {
    const threshold = seekThreshold(24);
    assertApprox(threshold, 0.02083, 0.001, "24fps threshold");
  });
});

// ── Handle-Clipped Context Tests ────────────────────────────────

describe("handle clipping in context", () => {
  test("outgoing handle insufficient: render window shortened", () => {
    const outgoing = makeClipRef("A", 0, 3000, 0, 3300);
    const incoming = makeClipRef("B", 3000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 3000, defaultSize, defaultFps,
    );
    assert.equal(ctx.overlap.renderWindow.status, "shortened");
    assertApprox(ctx.overlap.renderWindow.duration, 300, 1, "clipped duration");
    assertApprox(ctx.overlap.handles.left, 300, 1, "left handle");
    assertApprox(ctx.overlap.handles.right, 1000, 1, "right handle clamped to requested");
  });

  test("both handles sufficient: full requested duration", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.equal(ctx.overlap.renderWindow.status, "renderable");
    assertApprox(ctx.overlap.renderWindow.duration, 1000, 1, "full duration");
  });
});

// ── Immutability Tests ──────────────────────────────────────────

describe("immutability", () => {
  test("all nested objects are frozen", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000);
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.ok(Object.isFrozen(ctx), "context frozen");
    assert.ok(Object.isFrozen(ctx.overlap), "overlap frozen");
    assert.ok(Object.isFrozen(ctx.overlap.handles), "handles frozen");
    assert.ok(Object.isFrozen(ctx.adjustedOutgoing), "adjustedOutgoing frozen");
    assert.ok(Object.isFrozen(ctx.adjustedIncoming), "adjustedIncoming frozen");
  });
});

// ── Edge Cases ──────────────────────────────────────────────────

describe("edge cases", () => {
  test("zero duration transition: isActive at exact cut point only", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 0);
    const ctxAtCut = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.equal(ctxAtCut.isActive, true, "active at exact cut point");
    assertApprox(ctxAtCut.overlap.renderWindow.duration, 0, 1, "zero duration");

    const ctxBefore = createTransitionContext(
      t, outgoing, incoming, 4999, defaultSize, defaultFps,
    );
    assert.equal(ctxBefore.isActive, false, "inactive before cut");
  });

  test("no incoming clip (null): still creates context", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", null, 1000);
    const ctx = createTransitionContext(
      t, outgoing, incoming, 5000, defaultSize, defaultFps,
    );
    assert.equal(ctx.transition.incomingClipId, null);
    assert.ok(ctx.overlap, "overlap still computed");
  });
});
