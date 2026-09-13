/**
 * Sanity tests for shallow-equal.
 * Run with: node --import tsx --test tests/shallow-equal.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { shallowEqual } from "../src/features/editor/engine/shallow-equal";

test("returns true for the same primitive", () => {
  assert.equal(shallowEqual(1, 1), true);
  assert.equal(shallowEqual("a", "a"), true);
  assert.equal(shallowEqual(true, true), true);
  assert.equal(shallowEqual(null, null), true);
  assert.equal(shallowEqual(undefined, undefined), true);
});

test("returns false for different primitives", () => {
  assert.equal(shallowEqual(1, 2), false);
  assert.equal(shallowEqual("a", "b"), false);
  assert.equal(shallowEqual(null, 0), false);
});

test("returns true for two objects with identical key-value pairs", () => {
  const a = { x: 1, y: "hello" };
  const b = { x: 1, y: "hello" };
  assert.equal(shallowEqual(a, b), true);
});

test("returns false for two objects with different values", () => {
  const a = { x: 1, y: "hello" };
  const b = { x: 1, y: "world" };
  assert.equal(shallowEqual(a, b), false);
});

test("returns false for objects with different keys", () => {
  const a: Record<string, number> = { x: 1, y: 2 };
  const b: Record<string, number> = { x: 1, z: 2 };
  assert.equal(shallowEqual(a, b), false);
});

test("returns false for objects with different number of keys", () => {
  const a = { x: 1, y: 2 };
  const b = { x: 1, y: 2, z: 3 };
  assert.equal(shallowEqual(a, b), false);
});

test("handles nested objects by reference (one level only)", () => {
  const inner = { v: 1 };
  const a = { x: inner };
  const b = { x: inner };
  assert.equal(shallowEqual(a, b), true);
  const c = { x: { v: 1 } };
  assert.equal(shallowEqual(a, c), false, "nested object differences are not detected (by design)");
});

test("regression: playhead tick from 0 to 30 detects the change", () => {
  // Simulates the perf fix scenario: the selector returns { playheadTime: 30 }
  // but all other top-level fields are identical. shallowEqual must report
  // a difference so the consumer re-renders (playhead IS what changed).
  const a = { playheadTime: 0, fps: 30 };
  const b = { playheadTime: 30, fps: 30 };
  assert.equal(shallowEqual(a, b), false, "playhead change should NOT be equal");

  // Same playhead + same fps = same selector result.
  const c = { playheadTime: 30, fps: 30 };
  assert.equal(shallowEqual(b, c), true, "same selector result should be equal");
});

test("handles empty objects", () => {
  assert.equal(shallowEqual({}, {}), true);
});
