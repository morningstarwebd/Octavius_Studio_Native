/**
 * tests/segment-resize.test.ts
 *
 * D7: the track-header resize drag reports the CUMULATIVE delta from
 * pointer-down. Applying it to the live height (the old code) compounds it on
 * every rAF flush; it must apply to the base captured at drag start.
 *
 * RUN: node --import tsx --test tests/segment-resize.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { applySegmentResize } from "../src/features/editor/timeline/track-headers/segment-resize";

test("D7: cumulative deltas apply to the drag-start base, not the live height", () => {
	const base = { video: 36 };
	let current: Record<string, number> = { ...base };
	current = applySegmentResize(current, base, "video", 10, 24, 120, 36);
	current = applySegmentResize(current, base, "video", 20, 24, 120, 36);
	assert.equal(current.video, 56, "36 + 20, not 36 + 10 + 20");
});

test("D7: resize clamps to [min, max]", () => {
	const base = { video: 36 };
	assert.equal(applySegmentResize({}, base, "video", -100, 24, 120, 36).video, 24);
	assert.equal(applySegmentResize({}, base, "video", 1000, 24, 120, 36).video, 120);
});

test("D7: a group never captured falls back to its live height", () => {
	assert.equal(applySegmentResize({ audio: 50 }, {}, "audio", 5, 24, 120, 36).audio, 55);
});
