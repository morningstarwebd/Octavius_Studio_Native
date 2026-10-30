/**
 * recordly-crop-drag.test.ts — the crop editor's drag contract.
 *
 * `applyCropDrag` is the only place pointer movement becomes a `cropRegion`,
 * so its clamps are the user's guarantee that a drag can never push the crop
 * outside the source or collapse it to an unusable sliver.
 */
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	MIN_CROP_SPAN,
	applyCropDrag,
} from "../src/features/editor/recordly/crop-drag";
import type { CropRegion } from "../src/features/editor/recordly/types";

const crop = (x: number, y: number, width: number, height: number): CropRegion =>
	({ x, y, width, height });

/** Dragging divides pixels, so the result is compared to 1e-9. */
function assertCrop(actual: CropRegion, expected: CropRegion): void {
	for (const key of ["x", "y", "width", "height"] as const) {
		assert.ok(
			Math.abs(actual[key] - expected[key]) < 1e-9,
			`${key}: ${actual[key]} !== ${expected[key]}`,
		);
	}
}

describe("applyCropDrag move", () => {
	it("follows the pointer inside the source", () => {
		assertCrop(
			applyCropDrag(crop(0.2, 0.2, 0.5, 0.5), "move", 0.1, -0.1),
			crop(0.3, 0.1, 0.5, 0.5),
		);
	});

	it("stops at the source edges instead of overrunning", () => {
		assertCrop(
			applyCropDrag(crop(0.2, 0.2, 0.5, 0.5), "move", 9, 9),
			crop(0.5, 0.5, 0.5, 0.5),
		);
		assertCrop(
			applyCropDrag(crop(0.2, 0.2, 0.5, 0.5), "move", -9, -9),
			crop(0, 0, 0.5, 0.5),
		);
	});
});

describe("applyCropDrag corner", () => {
	it("resizes toward the pointer", () => {
		assertCrop(
			applyCropDrag(crop(0.2, 0.2, 0.6, 0.6), "se", 0.1, 0.1),
			crop(0.2, 0.2, 0.7, 0.7),
		);
		assertCrop(
			applyCropDrag(crop(0.2, 0.2, 0.6, 0.6), "nw", 0.1, 0.1),
			crop(0.3, 0.3, 0.5, 0.5),
		);
	});

	it("never collapses past the minimum span", () => {
		const next = applyCropDrag(crop(0.2, 0.2, 0.6, 0.6), "se", -9, -9);
		assert.ok(Math.abs(next.width - MIN_CROP_SPAN) < 1e-9);
		assert.ok(Math.abs(next.height - MIN_CROP_SPAN) < 1e-9);
		assert.equal(next.x, 0.2);
		assert.equal(next.y, 0.2);
	});

	it("never crosses the opposite corner", () => {
		const next = applyCropDrag(crop(0.2, 0.2, 0.6, 0.6), "nw", 9, 9);
		assert.ok(Math.abs(next.width - MIN_CROP_SPAN) < 1e-9);
		assert.ok(Math.abs(next.height - MIN_CROP_SPAN) < 1e-9);
		assert.ok(Math.abs(next.x + next.width - 0.8) < 1e-9);
		assert.ok(Math.abs(next.y + next.height - 0.8) < 1e-9);
	});

	it("stops at the source edge", () => {
		assertCrop(
			applyCropDrag(crop(0.2, 0.2, 0.6, 0.6), "se", 9, 9),
			crop(0.2, 0.2, 0.8, 0.8),
		);
	});
});

describe("applyCropDrag hygiene", () => {
	it("ignores non-finite deltas", () => {
		const origin = crop(0.2, 0.2, 0.6, 0.6);
		assertCrop(
			applyCropDrag(origin, "se", Number.NaN, Infinity),
			origin,
		);
	});

	it("normalises a hostile origin before dragging", () => {
		assertCrop(
			applyCropDrag(crop(-1, -1, 5, 5), "move", 0.1, 0.1),
			crop(0, 0, 1, 1),
		);
	});
});
