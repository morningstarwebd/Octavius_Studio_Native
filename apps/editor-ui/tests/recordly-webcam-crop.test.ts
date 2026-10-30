/**
 * Webcam crop maths: the mirror-aware mapping between the stored source crop
 * and the mirrored rect the editor/overlay draw, plus the view geometry used to
 * show only the cropped window.
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { applyCropDrag } from "../src/features/editor/recordly/crop-drag";
import type { CropRegion } from "../src/features/editor/recordly/types";
import {
	fromDisplayCrop,
	mirrorCropRegion,
	toDisplayCrop,
	webcamCropView,
} from "../src/features/editor/recordly/webcam-crop";

function assertCropClose(actual: CropRegion, expected: CropRegion): void {
	for (const key of ["x", "y", "width", "height"] as const) {
		assert.ok(
			Math.abs(actual[key] - expected[key]) < 1e-9,
			`${key}: ${actual[key]} != ${expected[key]}`,
		);
	}
}

describe("mirrorCropRegion", () => {
	it("leaves the full-source crop unchanged", () => {
		assert.deepEqual(mirrorCropRegion({ x: 0, y: 0, width: 1, height: 1 }), {
			x: 0,
			y: 0,
			width: 1,
			height: 1,
		});
	});

	it("maps the left edge to the right edge", () => {
		assert.deepEqual(
			mirrorCropRegion({ x: 0.1, y: 0.2, width: 0.5, height: 0.3 }),
			{
				x: 0.4,
				y: 0.2,
				width: 0.5,
				height: 0.3,
			},
		);
	});

	it("is its own inverse", () => {
		const crop = { x: 0.33, y: 0.12, width: 0.4, height: 0.6 };
		assertCropClose(mirrorCropRegion(mirrorCropRegion(crop)), crop);
	});

	it("repairs out-of-range input before mirroring", () => {
		assert.deepEqual(
			mirrorCropRegion({ x: -2, y: 0.5, width: 4, height: -1 }),
			{
				x: 0,
				y: 0.5,
				width: 1,
				height: 0.01,
			},
		);
	});
});

describe("display crop mapping", () => {
	it("round-trips through the mirrored display", () => {
		const stored: CropRegion = { x: 0.15, y: 0.05, width: 0.5, height: 0.5 };
		assertCropClose(fromDisplayCrop(toDisplayCrop(stored, true), true), stored);
	});

	it("is the identity when the webcam is not mirrored", () => {
		const stored: CropRegion = { x: 0.15, y: 0.05, width: 0.5, height: 0.5 };
		assert.deepEqual(toDisplayCrop(stored, false), stored);
		assert.deepEqual(fromDisplayCrop(stored, false), stored);
	});
});

describe("mirrored drag", () => {
	it("dragging the visual right edge extends the source left edge", () => {
		const stored: CropRegion = { x: 0.2, y: 0, width: 0.5, height: 1 };
		const display = toDisplayCrop(stored, true);
		const dragged = applyCropDrag(display, "se", 0.1, 0);
		const next = fromDisplayCrop(dragged, true);
		// Display grows to the right; mirrored back, the source grows leftward.
		assert.ok(Math.abs(next.width - 0.6) < 1e-9);
		assert.ok(Math.abs(next.x - 0.1) < 1e-9);
	});
});

describe("webcamCropView", () => {
	it("is the identity box for a default crop", () => {
		assert.deepEqual(
			webcamCropView({ x: 0, y: 0, width: 1, height: 1 }, 320, 180),
			{
				width: 320,
				height: 180,
				left: 0,
				top: 0,
			},
		);
	});

	it("scales the source up by the reciprocal of the crop span", () => {
		assert.deepEqual(
			webcamCropView({ x: 0.25, y: 0.1, width: 0.5, height: 0.5 }, 320, 180),
			{ width: 640, height: 360, left: -160, top: -36 },
		);
	});

	it("never divides by zero on a degenerate box", () => {
		const view = webcamCropView(null, 0, 0);
		assert.equal(view.width, 1);
		assert.equal(view.height, 1);
	});
});
