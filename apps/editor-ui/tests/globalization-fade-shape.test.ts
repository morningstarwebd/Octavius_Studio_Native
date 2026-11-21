/**
 * Phase 6 — shared fade geometry.
 * Pins the single quadratic shape used by BOTH the SVG fade curve and the
 * waveform overlay (which previously drew a straight line).
 *
 * Run with: node --import tsx --test tests/globalization-fade-shape.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	fadeInShape,
	fadeOutShape,
	fadeShapeFillPath,
	fadeShapePath,
} from "../src/lib/animation/fade-shape";

test("fadeInShape: ease-out control point at 0.6, control y on baseline", () => {
	const s = fadeInShape(2, 26, 42, 2);
	assert.deepEqual(s, { x0: 2, y0: 26, cx: 26, cy: 26, x1: 42, y1: 2 });
});

test("fadeOutShape: ease-in control point at 0.4, control y at top", () => {
	const s = fadeOutShape(2, 2, 42, 26);
	assert.deepEqual(s, { x0: 2, y0: 2, cx: 18, cy: 2, x1: 42, y1: 26 });
});

test("fadeShapePath emits the shared quadratic curve", () => {
	assert.equal(
		fadeShapePath(fadeInShape(0, 10, 100, 0)),
		"M0,10 Q60,10 100,0",
	);
});

test("fadeShapeFillPath closes along the baseline", () => {
	assert.equal(
		fadeShapeFillPath(fadeInShape(0, 10, 100, 0), 10),
		"M0,10 Q60,10 100,0 L100,10 L0,10 Z",
	);
});
