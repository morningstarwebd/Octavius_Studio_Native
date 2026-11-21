/**
 * A1 — time conversions preserve frame-exactness.
 * Run: node --import tsx --test tests/animation-core-time.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	DEFAULT_FPS,
	frameToMs,
	msToFrame,
	progressAt,
} from "../src/lib/animation/core/time";

test("msToFrame: integer frame from ms at exact fps", () => {
	assert.equal(msToFrame(1000, 30), 30);
	assert.equal(msToFrame(1000, 25), 25);
	assert.equal(msToFrame(1500, 30), 45);
});

test("frameToMs: exact inverse for integer fps", () => {
	assert.equal(frameToMs(30, 30), 1000);
	assert.equal(frameToMs(1, 25), 40);
	assert.equal(frameToMs(DEFAULT_FPS, DEFAULT_FPS), 1000);
});

test("progressAt: clamped to [0,1] inside a span", () => {
	assert.equal(progressAt(-100, 0, 1000), 0);
	assert.equal(progressAt(500, 0, 1000), 0.5);
	assert.equal(progressAt(2000, 0, 1000), 1);
});

test("progressAt: degenerate span resolves to an endpoint, non-finite to 0", () => {
	assert.equal(progressAt(5, 5, 5), 1);
	assert.equal(progressAt(4, 5, 5), 0);
	assert.equal(progressAt(Number.NaN, 0, 10), 0);
});

test("fps guard: invalid fps falls back to the default", () => {
	assert.equal(msToFrame(1000, 0), DEFAULT_FPS);
	assert.equal(msToFrame(1000, Number.NaN), DEFAULT_FPS);
	assert.equal(frameToMs(DEFAULT_FPS, -1), 1000);
});
