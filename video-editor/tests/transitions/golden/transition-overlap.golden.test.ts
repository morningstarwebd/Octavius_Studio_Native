/**
 * Golden regression tests for transition overlap computation.
 *
 * These tests establish baseline behavior for the transition system.
 * After each phase of the refactor, run these tests to verify no regressions.
 *
 * Run with: node --import tsx --test tests/transitions/golden/*.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  filterActiveClips,
  type MinimalClip,
  type MinimalTransition,
} from "../../../src/features/editor/player/filter-active-clips";
import { computeTransitionOverlap } from "../../../src/features/editor/engine/transition-overlap";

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

// ── Test fixtures ────────────────────────────────────────────────

function makeClip(
  id: string,
  displayFrom: number,
  displayTo: number,
): MinimalClip {
  return {
    id,
    display: { from: displayFrom, to: displayTo },
  };
}

function makeTransition(
  outgoingId: string,
  incomingId: string | null,
  alignment: "center" | "start" | "end",
  durationMs: number,
): MinimalTransition {
  return {
    outgoingClipId: outgoingId,
    incomingClipId: incomingId,
    alignment,
    durationMs,
  };
}

// Helper for canonical overlap tests — provides minimal trim/details
function computeOverlap(
  alignment: "center" | "start" | "end",
  durationMs: number,
  cutPoint: number,
  outDisplayTo: number,
  incDisplayFrom: number,
) {
  return computeTransitionOverlap(
    alignment,
    durationMs,
    cutPoint,
    { display: { from: 0, to: outDisplayTo }, trim: { from: 0, to: outDisplayTo }, details: {} },
    { display: { from: incDisplayFrom }, trim: { from: 0, to: 1 }, details: {} },
  );
}

// ── Phase 0: Alignment Tests ─────────────────────────────────────

describe("Alignment", () => {
  test("center alignment: overlap centered on cut", () => {
    const overlap = computeOverlap("center", 1000, 5000, 5000, 5000);
    assertApprox(overlap.presentationWindow.start, 4500, 1, "presentationWindow.start");
    assertApprox(overlap.presentationWindow.end, 5500, 1, "presentationWindow.end");
  });

  test("start alignment: overlap starts at cut", () => {
    const overlap = computeOverlap("start", 1000, 5000, 5000, 5000);
    assertApprox(overlap.presentationWindow.start, 5000, 1, "presentationWindow.start");
    assertApprox(overlap.presentationWindow.end, 6000, 1, "presentationWindow.end");
  });

  test("end alignment: overlap ends at cut", () => {
    const overlap = computeOverlap("end", 1000, 5000, 5000, 5000);
    assertApprox(overlap.presentationWindow.start, 4000, 1, "presentationWindow.start");
    assertApprox(overlap.presentationWindow.end, 5000, 1, "presentationWindow.end");
  });
});

// ── Phase 0: Active Clips During Transition ──────────────────────

describe("Active Clips", () => {
  test("both clips active during overlap", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const result = filterActiveClips(clips, transitions, 5000);
    const ids = result.map(c => c.id);

    assert.ok(ids.includes("A"), "outgoing clip active at cut");
    assert.ok(ids.includes("B"), "incoming clip active at cut");
  });

  test("only outgoing clip before overlap", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const result = filterActiveClips(clips, transitions, 4000);
    const ids = result.map(c => c.id);

    assert.deepEqual(ids, ["A"]);
  });

  test("only incoming clip after overlap", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const result = filterActiveClips(clips, transitions, 6000);
    const ids = result.map(c => c.id);

    assert.deepEqual(ids, ["B"]);
  });

  test("center alignment: both active from 4500 to 5500", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const resultStart = filterActiveClips(clips, transitions, 4500);
    assert.ok(resultStart.map(c => c.id).includes("A"), "A active at overlap start");
    assert.ok(resultStart.map(c => c.id).includes("B"), "B active at overlap start");

    const resultEnd = filterActiveClips(clips, transitions, 5500);
    assert.ok(resultEnd.map(c => c.id).includes("A"), "A active at overlap end");
    assert.ok(resultEnd.map(c => c.id).includes("B"), "B active at overlap end");
  });

  test("start alignment: both active from 5000 to 6000", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "start", 1000)];

    const resultStart = filterActiveClips(clips, transitions, 5000);
    assert.ok(resultStart.map(c => c.id).includes("A"), "A active at overlap start");
    assert.ok(resultStart.map(c => c.id).includes("B"), "B active at overlap start");

    const resultEnd = filterActiveClips(clips, transitions, 6000);
    assert.ok(resultEnd.map(c => c.id).includes("A"), "A active at overlap end");
    assert.ok(resultEnd.map(c => c.id).includes("B"), "B active at overlap end");
  });

  test("end alignment: both active from 4000 to 5000", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "end", 1000)];

    const resultStart = filterActiveClips(clips, transitions, 4000);
    assert.ok(resultStart.map(c => c.id).includes("A"), "A active at overlap start");
    assert.ok(resultStart.map(c => c.id).includes("B"), "B active at overlap start");

    const resultEnd = filterActiveClips(clips, transitions, 5000);
    assert.ok(resultEnd.map(c => c.id).includes("A"), "A active at overlap end");
    assert.ok(resultEnd.map(c => c.id).includes("B"), "B active at overlap end");
  });
});

// ── Phase 0: Timeline Edit Regression Tests ──────────────────────

describe("Timeline Edits", () => {
  test("trim before transition: overlap adjusts to new cut", () => {
    const clips = [
      makeClip("A", 0, 4000),
      makeClip("B", 4000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const result = filterActiveClips(clips, transitions, 4000);
    const ids = result.map(c => c.id);

    assert.ok(ids.includes("A"), "outgoing active at new cut");
    assert.ok(ids.includes("B"), "incoming active at new cut");
  });

  test("trim after transition: overlap adjusts", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 8000),
    ];
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const result = filterActiveClips(clips, transitions, 5000);
    const ids = result.map(c => c.id);

    assert.ok(ids.includes("A"), "outgoing active");
    assert.ok(ids.includes("B"), "incoming active");
  });

  test("ripple delete: transition adjusts to new cut", () => {
    const clips = [
      makeClip("A", 0, 3000),
      makeClip("C", 3000, 6000),
    ];
    const transitions = [makeTransition("A", "C", "center", 1000)];

    const result = filterActiveClips(clips, transitions, 3000);
    const ids = result.map(c => c.id);

    assert.ok(ids.includes("A"), "outgoing active at ripple point");
    assert.ok(ids.includes("C"), "incoming active at ripple point");
  });

  test("ripple insert: transition overlap still uses original cut", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 7000, 12000),
    ];
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const resultAtCut = filterActiveClips(clips, transitions, 5000);
    const idsAtCut = resultAtCut.map(c => c.id);
    assert.ok(idsAtCut.includes("A"), "A active at cut");
    assert.ok(idsAtCut.includes("B"), "B active at cut (current behavior)");

    const resultAtGap = filterActiveClips(clips, transitions, 6500);
    assert.deepEqual(resultAtGap.map(c => c.id), []);

    const resultAtB = filterActiveClips(clips, transitions, 7500);
    assert.deepEqual(resultAtB.map(c => c.id), ["B"]);
  });
});

// ── Phase 0: Edge Cases ──────────────────────────────────────────

describe("Edge Cases", () => {
  test("zero duration transition", () => {
    const clips = [
      makeClip("A", 0, 5000),
      makeClip("B", 5000, 10000),
    ];
    const transitions = [makeTransition("A", "B", "center", 0)];

    const result = filterActiveClips(clips, transitions, 5000);
    const ids = result.map(c => c.id);

    assert.ok(ids.includes("A"), "outgoing active");
    assert.ok(ids.includes("B"), "incoming active");
  });

  test("no incoming clip (edge transition)", () => {
    const clips = [makeClip("A", 0, 5000)];
    const transitions = [makeTransition("A", null, "center", 1000)];

    const result = filterActiveClips(clips, transitions, 4500);
    assert.ok(result.map(c => c.id).includes("A"), "clip active");
  });

  test("nonexistent clip in transition", () => {
    const clips = [makeClip("A", 0, 5000)];
    const transitions = [makeTransition("A", "NONEXISTENT", "center", 1000)];

    const result = filterActiveClips(clips, transitions, 5000);
    assert.ok(result.map(c => c.id).includes("A"), "clip active");
  });

  test("empty clips with transitions", () => {
    const transitions = [makeTransition("A", "B", "center", 1000)];

    const result = filterActiveClips([], transitions, 5000);
    assert.deepEqual(result, []);
  });

  test("multiple transitions on same clip", () => {
    const clips = [
      makeClip("A", 0, 3000),
      makeClip("B", 3000, 6000),
      makeClip("C", 6000, 9000),
    ];
    const transitions = [
      makeTransition("A", "B", "center", 1000),
      makeTransition("B", "C", "center", 1000),
    ];

    const resultStart = filterActiveClips(clips, transitions, 3000);
    assert.ok(resultStart.map(c => c.id).includes("A"), "A active at B start");
    assert.ok(resultStart.map(c => c.id).includes("B"), "B active at B start");

    const resultEnd = filterActiveClips(clips, transitions, 6000);
    assert.ok(resultEnd.map(c => c.id).includes("B"), "B active at B end");
    assert.ok(resultEnd.map(c => c.id).includes("C"), "C active at B end");

    const resultMid = filterActiveClips(clips, transitions, 4500);
    assert.deepEqual(resultMid.map(c => c.id), ["B"]);
  });
});

// ── Phase 0: Performance Tests ───────────────────────────────────

describe("Performance", () => {
  test("filterActiveClips handles 1000 clips in < 50ms", () => {
    const clips: MinimalClip[] = Array.from({ length: 1000 }, (_, i) => ({
      id: `c${i}`,
      display: { from: i * 100, to: (i + 1) * 100 },
    }));
    const transitions: MinimalTransition[] = Array.from({ length: 100 }, (_, i) => ({
      outgoingClipId: `c${i * 10}`,
      incomingClipId: i % 2 === 0 ? `c${i * 10 + 1}` : null,
      alignment: "center" as const,
      durationMs: 50,
    }));

    const t0 = Date.now();
    const result = filterActiveClips(clips, transitions, 5000);
    const dt = Date.now() - t0;

    assert.ok(result.length > 0);
    assert.ok(dt < 50, `filter should be fast, took ${dt}ms`);
  });
});
