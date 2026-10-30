/**
 * recordly time-map-and-regions behaviour tests (part 3 of 3).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	type ClipRegion,
	type ZoomDepth,
	type ZoomRegion,
} from "../src/features/editor/recordly";
import {
	DEFAULT_CAMERA,
	DEFAULT_CURSOR,
	DEFAULT_WEBCAM_OVERLAY,
	hasActiveRecordlyContent,
	normalizeClipRegions,
	normalizeRecordlyData,
	normalizeZoomRegions,
	parseRecordlyData,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

function zoomRegion(
	id: string,
	startMs: number,
	endMs: number,
	depth: ZoomDepth = 3,
	focus: { cx: number; cy: number } = { cx: 0.5, cy: 0.5 },
): ZoomRegion {
	return { id, startMs, endMs, depth, focus };
}

function clip(
	id: string,
	startMs: number,
	endMs: number,
	speed = 1,
	sourceStartMs?: number,
): ClipRegion {
	return {
		id,
		startMs,
		endMs,
		speed,
		...(sourceStartMs === undefined ? {} : { sourceStartMs }),
	};
}

describe("structural normalisation", () => {
	const base = () => parseRecordlyData({}).data;

	it("orders zoom regions and forces a non-empty span", () => {
		const kept = normalizeZoomRegions(
			[
				zoomRegion("b", 4000, 20000),
				zoomRegion("a", 1000, 1500),
				zoomRegion("", 0, 10),
			],
			5000,
		);
		expect(kept.map((r) => [r.id, r.startMs, r.endMs])).toEqual([
			["a", 1000, 1500],
			["b", 4000, 5000],
		]);
		expect(normalizeZoomRegions([zoomRegion("x", -100, 0)], 0)).toMatchObject([
			{ startMs: 0, endMs: 1 },
		]);
	});

	it("sorts telemetry but preserves the authored clip sequence", () => {
		const data = normalizeRecordlyData(
			{
				...base(),
				camera: {
					...DEFAULT_CAMERA,
					regions: [
						zoomRegion("late", 3000, 9000),
						zoomRegion("early", 1000, 2000),
					],
				},
				cursor: {
					...DEFAULT_CURSOR,
					telemetry: [
						{ timeMs: 200, cx: 0.5, cy: 0.5 },
						{ timeMs: 100, cx: 0.2, cy: 0.2 },
					],
				},
				clipRegions: [clip("second", 3000, 9000), clip("first", 0, 1000, 0)],
			},
			4000,
		);
		expect(data.camera.regions.map((r) => r.id)).toEqual(["early", "late"]);
		expect(data.camera.regions[1]?.endMs).toBe(4000);
		expect(data.cursor.telemetry.map((p) => p.timeMs)).toEqual([100, 200]);
		expect(data.clipRegions.map((c) => [c.id, c.endMs])).toEqual([
			["second", 4000],
			["first", 1000],
		]);
		// The schema floors region speed at 0.0625, so the zero guard lives here.
		expect(normalizeClipRegions([clip("f", 0, 1000, 0)], 5000)[0]?.speed).toBe(
			1,
		);
	});

	it("answers whether any feature is worth rendering", () => {
		expect(hasActiveRecordlyContent(base())).toBe(false);
		const zoomed = {
			...base(),
			camera: { ...DEFAULT_CAMERA, regions: [zoomRegion("z", 0, 100)] },
		};
		expect(hasActiveRecordlyContent(zoomed)).toBe(true);
		expect(hasActiveRecordlyContent({ ...zoomed, enabled: false })).toBe(false);
		const ghostCursor = {
			...base(),
			cursor: {
				...DEFAULT_CURSOR,
				enabled: false,
				telemetry: [{ timeMs: 0, cx: 0.5, cy: 0.5 }],
			},
		};
		expect(hasActiveRecordlyContent(ghostCursor)).toBe(false);
		expect(
			hasActiveRecordlyContent({
				...base(),
				webcam: { ...DEFAULT_WEBCAM_OVERLAY, enabled: true },
			}),
		).toBe(true);
		expect(
			hasActiveRecordlyContent({ ...base(), clipRegions: [clip("a", 0, 100)] }),
		).toBe(true);
	});
});
