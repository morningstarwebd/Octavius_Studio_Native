/**
 * recordly-preview-focus.test.ts — the preview focus-drag contract.
 *
 * `focusFromPreviewPoint` is the only place a monitor pointer becomes stored
 * region focus, so its clamp is what guarantees a drag can never ask the camera
 * for pixels outside the recorded frame at that zoom depth.
 */
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { focusFromPreviewPoint } from "../src/features/editor/recordly/preview-focus";

describe("focusFromPreviewPoint", () => {
	it("keeps an in-bounds point as the focus", () => {
		const focus = focusFromPreviewPoint({ x: 0.25, y: 0.75 }, 4);
		assert.deepEqual(focus, { cx: 0.25, cy: 0.75 });
	});

	it("leaves the centre alone at every depth", () => {
		for (const depth of [1, 2, 3, 4, 5, 6] as const) {
			assert.deepEqual(focusFromPreviewPoint({ x: 0.5, y: 0.5 }, depth), {
				cx: 0.5,
				cy: 0.5,
			});
		}
	});

	it("clamps to the visible bounds of the deepest zoom", () => {
		// depth 6 is 5.0x, so 1 / (2 * 5) = 10% of the frame is unreachable.
		assert.deepEqual(focusFromPreviewPoint({ x: 0, y: 1 }, 6), {
			cx: 0.1,
			cy: 0.9,
		});
	});

	it("clamps pointer values that overshoot the frame", () => {
		assert.deepEqual(focusFromPreviewPoint({ x: -2, y: 3 }, 3), {
			cx: 1 / (2 * 1.8),
			cy: 1 - 1 / (2 * 1.8),
		});
	});

	it("falls back to the centre for hostile numbers", () => {
		assert.deepEqual(focusFromPreviewPoint({ x: Number.NaN, y: Infinity }, 2), {
			cx: 0.5,
			cy: 0.5,
		});
	});
});
