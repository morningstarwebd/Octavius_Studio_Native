/**
 * recordly-region-edit.test.ts — the timeline drag contract for zoom regions.
 *
 * `retimeRegion` is the only place the overlay's pixel drag becomes stored
 * region time, so its clamps are the user's guarantee that a drag can never
 * write a region outside the clip or collapse one to nothing.
 */
import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
	MIN_ZOOM_REGION_MS,
	retimeRegion,
} from "../src/features/editor/recordly/zoom-regions";
import type { ZoomRegion } from "../src/features/editor/recordly/types";

const region = (startMs: number, endMs: number): ZoomRegion => ({
	id: "r",
	startMs,
	endMs,
	depth: 3,
	focus: { cx: 0.5, cy: 0.5 },
	mode: "auto",
});

describe("retimeRegion move", () => {
	it("keeps the span and follows the pointer", () => {
		const next = retimeRegion(region(2000, 4000), "move", 2600, 10000);
		assert.deepEqual([next.startMs, next.endMs], [2600, 4600]);
	});

	it("stops at the clip head instead of going negative", () => {
		const next = retimeRegion(region(2000, 4000), "move", -9000, 10000);
		assert.deepEqual([next.startMs, next.endMs], [0, 2000]);
	});

	it("stops at the clip tail instead of overrunning it", () => {
		const next = retimeRegion(region(2000, 4000), "move", 99999, 10000);
		assert.deepEqual([next.startMs, next.endMs], [8000, 10000]);
	});

	it("rounds a fractional drag to whole milliseconds", () => {
		const next = retimeRegion(region(1000, 2000), "move", 1500.6, 9000);
		assert.equal(next.startMs, 1501);
	});
});

describe("retimeRegion resize", () => {
	it("moves the in-point but never past the out-point minus the minimum", () => {
		const next = retimeRegion(region(2000, 4000), "start", 99999, 10000);
		assert.equal(next.startMs, 4000 - MIN_ZOOM_REGION_MS);
		assert.equal(next.endMs, 4000);
	});

	it("clamps the in-point to the clip head", () => {
		const next = retimeRegion(region(2000, 4000), "start", -500, 10000);
		assert.equal(next.startMs, 0);
	});

	it("moves the out-point but never below the minimum span", () => {
		const next = retimeRegion(region(2000, 4000), "end", 2010, 10000);
		assert.equal(next.endMs, 2000 + MIN_ZOOM_REGION_MS);
	});

	it("clamps the out-point to the clip tail", () => {
		const next = retimeRegion(region(2000, 4000), "end", 40000, 10000);
		assert.equal(next.endMs, 10000);
	});

	it("leaves an untouched edge alone", () => {
		const source = region(2000, 4000);
		assert.equal(retimeRegion(source, "end", 4000, 10000).startMs, 2000);
		assert.equal(retimeRegion(source, "start", 2000, 10000).endMs, 4000);
	});
});

describe("retimeRegion determinism", () => {
	it("is a pure function of its arguments", () => {
		const source = region(2000, 4000);
		const first = retimeRegion(source, "move", 3000, 10000);
		const second = retimeRegion(source, "move", 3000, 10000);
		assert.deepEqual(first, second);
		assert.deepEqual(source, region(2000, 4000));
	});
});
