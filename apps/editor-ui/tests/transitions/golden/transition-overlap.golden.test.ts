/**
 * Golden regression tests for transition overlap computation.
 *
 * The clip-activation cases that exercised the old browser render path
 * (`player/filter-active-clips.ts`) were removed with it; the canonical
 * overlap contract below covers `engine/transition-overlap.ts`, which the
 * engine and the export snapshot both rely on.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { computeTransitionOverlap } from "../../../src/features/editor/engine/transition-overlap";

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
