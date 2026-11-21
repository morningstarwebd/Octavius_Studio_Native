/**
 * Phase 3 — shared timeline geometry helpers.
 * Run with: node --import tsx --test tests/globalization-timeline-math.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	frameToPxWithScroll,
	KEYFRAME_INTERVALS_SECONDS,
	NICE_INTERVALS_SECONDS,
	pickNiceInterval,
	roundPx2,
} from "../src/lib/timeline-math";

test("pickNiceInterval: full ladder (timeline ruler)", () => {
	assert.equal(pickNiceInterval(100, 7), 0.1);
	assert.equal(pickNiceInterval(100, 72), 1);
	assert.equal(pickNiceInterval(1, 1000), 60); // falls back to last
});

test("pickNiceInterval: keyframe ladder is coarser", () => {
	assert.equal(pickNiceInterval(100, 7, KEYFRAME_INTERVALS_SECONDS), 0.25);
	assert.equal(KEYFRAME_INTERVALS_SECONDS[0], 0.25);
	assert.ok(NICE_INTERVALS_SECONDS.length > KEYFRAME_INTERVALS_SECONDS.length);
});

test("frameToPxWithScroll preserves the preview render bar contract", () => {
	assert.equal(frameToPxWithScroll(30, 30, 0.1, 0), 100);
	assert.equal(frameToPxWithScroll(30, 30, 0.1, 25), 75);
});

test("roundPx2 is re-exported from numeric", () => {
	assert.equal(roundPx2(12.345), 12.35);
});
