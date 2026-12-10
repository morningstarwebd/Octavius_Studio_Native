/**
 * tests/source-stepped-time.test.ts
 *
 * Regression for the frame-step wedge found in shell qualification: after
 * pausing, `currentTime` commonly sits an epsilon below a frame boundary
 * (t*fps = 150.99996). The old `floor(t*fps + 1e-7) + 1` target then equals
 * the current time, so Next Frame never advances.
 *
 * RUN: node --import tsx --test tests/source-stepped-time.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { steppedTime } from "../src/features/editor/panels/source-monitor-actions";

const FPS = 30;
const DUR = 663;

test("step forward from just below a boundary advances (the wedge case)", () => {
	const t = 5.033332; // t*30 = 150.99996
	const next = steppedTime(t, FPS, 1, DUR);
	assert.ok(next > t + 0.02, `expected advance, got ${next} from ${t}`);
	assert.ok(Math.abs(next - 152 / FPS) < 1e-9);
});

test("step forward from mid-frame goes to the next boundary", () => {
	assert.ok(Math.abs(steppedTime(5.05, FPS, 1, DUR) - 152 / FPS) < 1e-9);
});

test("step forward from an exact boundary goes to the following frame", () => {
	assert.ok(Math.abs(steppedTime(151 / FPS, FPS, 1, DUR) - 152 / FPS) < 1e-9);
});

test("step backward from just below a boundary goes to the previous frame", () => {
	assert.ok(Math.abs(steppedTime(5.033332, FPS, -1, DUR) - 150 / FPS) < 1e-9);
});

test("steps clamp at 0 and at duration", () => {
	assert.equal(steppedTime(0, FPS, -1, DUR), 0);
	assert.ok(steppedTime(DUR, FPS, 1, DUR) <= DUR);
	assert.equal(steppedTime(0.01, FPS, -1, DUR), 0);
});

test("degenerate fps/duration returns 0 instead of NaN", () => {
	assert.equal(steppedTime(1, 0, 1, DUR), 0);
	assert.equal(steppedTime(1, FPS, 1, -1), 0);
});
