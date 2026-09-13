/**
 * Sanity tests for the active-clips filter and transition overlap math.
 * Run with: node --import tsx --test tests/filter-active-clips.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  filterActiveClips,
  type MinimalClip,
  type MinimalTransition,
} from "../src/features/editor/player/filter-active-clips";
import { computeTransitionOverlap } from "../src/features/editor/engine/transition-overlap";

test("filterActiveClips: empty input returns empty output", () => {
  assert.deepEqual(filterActiveClips([], [], 0), []);
});

test("filterActiveClips: returns clips within their display range", () => {
  const clips: MinimalClip[] = [
    { id: "a", display: { from: 0, to: 1000 } },
    { id: "b", display: { from: 1000, to: 2000 } },
    { id: "c", display: { from: 2000, to: 3000 } },
  ];
  assert.deepEqual(filterActiveClips(clips, [], 500).map((c) => c.id), ["a"]);
  assert.deepEqual(filterActiveClips(clips, [], 1500).map((c) => c.id), ["b"]);
  assert.deepEqual(filterActiveClips(clips, [], 2500).map((c) => c.id), ["c"]);
  assert.deepEqual(filterActiveClips(clips, [], 3500), []);
});

test("filterActiveClips: returns both clips during a transition overlap", () => {
  const clips: MinimalClip[] = [
    { id: "out", display: { from: 0, to: 1000 } },
    { id: "in", display: { from: 1000, to: 2000 } },
  ];
  const transitions: MinimalTransition[] = [
    {
      outgoingClipId: "out",
      incomingClipId: "in",
      alignment: "center",
      durationMs: 200,
    },
  ];
  // 1000ms is the cut point; the overlap is [900, 1100]
  const result = filterActiveClips(clips, transitions, 1000).map((c) => c.id);
  assert.ok(result.includes("out"), "outgoing clip should be in result");
  assert.ok(result.includes("in"), "incoming clip should be in result");
});

test("filterActiveClips: returns single clip when not in transition", () => {
  const clips: MinimalClip[] = [
    { id: "out", display: { from: 0, to: 1000 } },
    { id: "in", display: { from: 1000, to: 2000 } },
  ];
  const transitions: MinimalTransition[] = [
    {
      outgoingClipId: "out",
      incomingClipId: "in",
      alignment: "center",
      durationMs: 200,
    },
  ];
  const result = filterActiveClips(clips, transitions, 500).map((c) => c.id);
  assert.deepEqual(result, ["out"]);
});

test("filterActiveClips: handles transition with no incoming clip (edge transition)", () => {
  const clips: MinimalClip[] = [
    { id: "a", display: { from: 0, to: 1500 } },
  ];
  const transitions: MinimalTransition[] = [
    {
      outgoingClipId: "a",
      incomingClipId: null,
      alignment: "center",
      durationMs: 200,
    },
  ];
  const result = filterActiveClips(clips, transitions, 1400).map((c) => c.id);
  assert.ok(result.includes("a"));
});

test("filterActiveClips: large input, must be O(N+M)", () => {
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

// ── Canonical overlap tests (via transition-overlap.ts) ────────

test("computeTransitionOverlap: center alignment", () => {
  const overlap = computeTransitionOverlap(
    "center", 200, 1000,
    { display: { from: 0, to: 1000 }, trim: { from: 0, to: 1 }, details: {} },
    { display: { from: 1000, to: 2000 } as { from: number }, trim: { from: 0, to: 1 }, details: {} },
  );
  assert.equal(overlap.presentationWindow.start, 900);
  assert.equal(overlap.presentationWindow.end, 1100);
});

test("computeTransitionOverlap: start alignment", () => {
  const overlap = computeTransitionOverlap(
    "start", 200, 1000,
    { display: { from: 0, to: 1000 }, trim: { from: 0, to: 1 }, details: {} },
    { display: { from: 1000, to: 2000 } as { from: number }, trim: { from: 0, to: 1 }, details: {} },
  );
  assert.equal(overlap.presentationWindow.start, 1000);
  assert.equal(overlap.presentationWindow.end, 1200);
});

test("computeTransitionOverlap: end alignment", () => {
  const overlap = computeTransitionOverlap(
    "end", 200, 1000,
    { display: { from: 0, to: 1000 }, trim: { from: 0, to: 1 }, details: {} },
    { display: { from: 1000, to: 2000 } as { from: number }, trim: { from: 0, to: 1 }, details: {} },
  );
  assert.equal(overlap.presentationWindow.start, 800);
  assert.equal(overlap.presentationWindow.end, 1000);
});
