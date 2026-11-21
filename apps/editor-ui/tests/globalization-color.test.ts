/**
 * Phase 1 — shared color primitives.
 * Pins the exact behavior that was previously private to the HSL eyedropper.
 *
 * Run with: node --import tsx --test tests/globalization-color.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	clampRange,
	luma709,
	normalizeRgbInput,
	rgbToHex,
	rgbToHSL,
} from "../src/lib/color";

test("luma709: Rec.709 weights", () => {
	assert.ok(Math.abs(luma709(1, 0, 0) - 0.2126) < 1e-9);
	assert.ok(Math.abs(luma709(0, 1, 0) - 0.7152) < 1e-9);
	assert.ok(Math.abs(luma709(0, 0, 1) - 0.0722) < 1e-9);
});

test("rgbToHSL: achromatic and primary colors", () => {
	assert.deepEqual(rgbToHSL(0.5, 0.5, 0.5), { h: 0, s: 0, l: 50 });
	const red = rgbToHSL(1, 0, 0);
	assert.ok(Math.abs(red.h) < 1e-9);
	assert.ok(Math.abs(red.s - 100) < 1e-9);
	assert.ok(Math.abs(red.l - 50) < 1e-9);
});

test("rgbToHex: clamps and pads", () => {
	assert.equal(rgbToHex(1, 0, 0), "#ff0000");
	assert.equal(rgbToHex(0, 0.5, 1), "#0080ff");
	assert.equal(rgbToHex(-1, 2, 0), "#00ff00");
});

test("normalizeRgbInput: detects 0-255 vs 0-1 samples", () => {
	assert.deepEqual(normalizeRgbInput(255, 128, 0), [1, 128 / 255, 0]);
	assert.deepEqual(normalizeRgbInput(1, 0.5, 0), [1, 0.5, 0]);
});

test("clampRange: spread bounded to min/max", () => {
	assert.deepEqual(clampRange(40, 80, 0, 360), { min: 40, max: 80 });
	assert.deepEqual(clampRange(-10, 10, 0, 100), { min: 0, max: 10 });
});
