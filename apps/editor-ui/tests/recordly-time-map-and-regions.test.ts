/**
 * recordly time-map-and-regions behaviour tests (part 1 of 3).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	type ClipRegion,
	type SourceClockClip,
	type ZoomDepth,
	type ZoomRegion,
} from "../src/features/editor/recordly";
import {
	ZOOM_DEPTH_SCALES,
	clampFocusToScale,
	computeRegionStrength,
	findClipRegionAt,
	getClipSourceEndMs,
	getClipSourceStartMs,
	getEffectivePlaybackRate,
	getFocusBoundsForScale,
	getZoomScale,
	mapTimelineTimeToSourceTime,
	sourceRange,
	sourceSpanMs,
	sourceToTimelineMs,
	timelineToSourceMs,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

const TRIM_FROM = 2000;

function clipWith(overrides: Partial<SourceClockClip> = {}): SourceClockClip {
	return {
		display: { from: 0, to: 4000 },
		trim: { from: TRIM_FROM, to: TRIM_FROM + 6000 },
		details: {},
		...overrides,
	};
}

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

describe("effective playback rate", () => {
	it("multiplies the remap and the rate, ignoring junk", () => {
		expect(getEffectivePlaybackRate({})).toBe(1);
		expect(
			getEffectivePlaybackRate({ timeRemap: 200, playbackRate: 1.5 }),
		).toBe(3);
		expect(getEffectivePlaybackRate({ timeRemap: 50 })).toBe(0.5);
		expect(
			getEffectivePlaybackRate({ timeRemap: "200", playbackRate: null }),
		).toBe(1);
	});

	it("never lets the clock stop", () => {
		expect(getEffectivePlaybackRate({ timeRemap: 1 })).toBe(0.0625);
		expect(getEffectivePlaybackRate({ playbackRate: -4 })).toBe(0.0625);
		expect(getEffectivePlaybackRate({ timeRemap: 0, playbackRate: 0 })).toBe(
			0.0625,
		);
	});
});

describe("timeline to source mapping", () => {
	it("anchors the display in-point on the trim in-point", () => {
		const clip = clipWith();
		expect(timelineToSourceMs(clip, 0)).toBe(TRIM_FROM);
		expect(timelineToSourceMs(clip, 1000)).toBe(TRIM_FROM + 1000);
		expect(sourceToTimelineMs(clip, TRIM_FROM + 1000)).toBe(1000);
	});

	it("stretches source time by the effective rate and round-trips", () => {
		const clip = clipWith({
			display: { from: 0, to: 2000 },
			details: { timeRemap: 200 },
		});
		expect(timelineToSourceMs(clip, 1000)).toBe(TRIM_FROM + 2000);
		for (const timelineMs of [0, 437, 1000, 1999]) {
			expect(
				sourceToTimelineMs(clip, timelineToSourceMs(clip, timelineMs)),
			).toBeCloseTo(timelineMs, 6);
		}
	});

	it("reports the covered source span and range", () => {
		expect(
			sourceSpanMs(
				clipWith({
					display: { from: 1000, to: 3000 },
					details: { timeRemap: 150 },
				}),
			),
		).toBe(3000);
		expect(sourceSpanMs(clipWith({ display: { from: 3000, to: 1000 } }))).toBe(
			0,
		);
		expect(
			sourceRange(
				clipWith({
					display: { from: 0, to: 2000 },
					details: { timeRemap: 200 },
				}),
			),
		).toEqual({
			from: TRIM_FROM,
			to: TRIM_FROM + 4000,
		});
	});

	it("mirrors source time inside the trim window when reversed", () => {
		const clip = clipWith({ details: { reverse: true } });
		// The very first frame lands half a millisecond short of the trim out-point.
		expect(timelineToSourceMs(clip, 0)).toBe(TRIM_FROM + 5999.5);
		expect(timelineToSourceMs(clip, 1000)).toBe(TRIM_FROM + 5000);
		expect(timelineToSourceMs(clip, 4000)).toBe(TRIM_FROM + 2000);
		expect(sourceToTimelineMs(clip, TRIM_FROM + 5000)).toBe(1000);
		expect(sourceRange(clip)).toEqual({
			from: TRIM_FROM + 2000,
			to: TRIM_FROM + 5999.5,
		});
	});

	it("ignores the reversal flag on an empty trim window", () => {
		expect(
			timelineToSourceMs(
				clipWith({
					trim: { from: 3000, to: 3000 },
					details: { reverse: true },
				}),
				1000,
			),
		).toBe(4000);
	});
});

describe("recordly clip-region source offsets", () => {
	it("defaults the in-point to the timeline in-point", () => {
		expect(getClipSourceStartMs(clip("a", 1200, 2000))).toBe(1200);
		expect(getClipSourceStartMs({ startMs: 1200, sourceStartMs: 900 })).toBe(
			900,
		);
		expect(
			getClipSourceStartMs({ startMs: 1200, sourceStartMs: Number.NaN }),
		).toBe(1200);
	});

	it("advances through source material at the region speed", () => {
		expect(getClipSourceEndMs(clip("a", 0, 1000, 2, 500))).toBe(2500);
		expect(
			[1, 0, Number.NaN].every(
				(s) => getClipSourceEndMs(clip("a", 0, 1000, s)) === 1000,
			),
		).toBe(true);
		expect(getClipSourceEndMs(clip("a", 3000, 2000, 2, 500))).toBe(500);
		expect(getClipSourceEndMs(clip("a", 0, 101, 1.5))).toBe(152);
	});

	it("maps timeline time through the regions and leaves gaps alone", () => {
		const regions = [clip("b", 5000, 6000, 2, 1000), clip("a", 0, 4000, 1)];
		expect(mapTimelineTimeToSourceTime(5500, regions)).toBe(2000);
		// Timeline time is rounded before the speed is applied.
		expect(mapTimelineTimeToSourceTime(5050.4, regions)).toBe(1100);
		expect(mapTimelineTimeToSourceTime(4500, regions)).toBe(4500);
		expect(mapTimelineTimeToSourceTime(6000, regions)).toBe(6000);
		expect(mapTimelineTimeToSourceTime(101, regions)).toBe(101);
	});

	it("finds the owning region with an exclusive out-point", () => {
		const regions = [clip("a", 0, 1000), clip("b", 900, 2000)];
		expect(findClipRegionAt(0, regions)?.id).toBe("a");
		expect(findClipRegionAt(1000, regions)?.id).toBe("b");
		expect(findClipRegionAt(2500, regions)).toBeNull();
		expect(findClipRegionAt(1200, [clip("c", 0, 1000)])).toBeNull();
	});
});

describe("zoom scale and focus bounds", () => {
	it("maps each documented depth to its scale", () => {
		const expected: Array<[ZoomDepth, number]> = [
			[1, 1.25],
			[2, 1.5],
			[3, 1.8],
			[4, 2.2],
			[5, 3.5],
			[6, 5],
		];
		for (const [depth, scale] of expected)
			expect(getZoomScale({ depth })).toBe(scale);
		expect(Object.values(ZOOM_DEPTH_SCALES)).toEqual([
			1.25, 1.5, 1.8, 2.2, 3.5, 5,
		]);
	});

	it("falls back to the gentlest scale for an unknown depth", () => {
		expect(getZoomScale({ depth: 9 as ZoomDepth })).toBe(ZOOM_DEPTH_SCALES[1]);
		expect(getZoomScale({ depth: undefined as unknown as ZoomDepth })).toBe(
			ZOOM_DEPTH_SCALES[1],
		);
	});

	it("shrinks the focus box as the zoom tightens", () => {
		expect(getFocusBoundsForScale(1)).toEqual({
			minX: 0.5,
			maxX: 0.5,
			minY: 0.5,
			maxY: 0.5,
		});
		expect(getFocusBoundsForScale(2)).toEqual({
			minX: 0.25,
			maxX: 0.75,
			minY: 0.25,
			maxY: 0.75,
		});
		expect(getFocusBoundsForScale(4)).toEqual({
			minX: 0.125,
			maxX: 0.875,
			minY: 0.125,
			maxY: 0.875,
		});
		expect(getFocusBoundsForScale(0.5)).toEqual(getFocusBoundsForScale(1));
	});

	it("keeps a focus inside what the scale can actually show", () => {
		expect(clampFocusToScale({ cx: 0.02, cy: 0.98 }, 5)).toEqual({
			cx: 0.1,
			cy: 0.9,
		});
		expect(clampFocusToScale({ cx: 0.4, cy: 0.6 }, 1)).toEqual({
			cx: 0.5,
			cy: 0.5,
		});
		expect(clampFocusToScale({ cx: 0.3, cy: 0.7 }, 1.25)).toEqual({
			cx: 0.4,
			cy: 0.6,
		});
	});
});

describe("region strength envelope", () => {
	const region = zoomRegion("r", 2000, 6000);

	it("is silent outside the animated window", () => {
		expect(computeRegionStrength(region, 1500)).toBe(0);
		expect(computeRegionStrength(region, 7016)).toBe(0);
	});

	it("holds at full strength across the authored span", () => {
		expect(computeRegionStrength(region, 3500)).toBe(1);
		expect(computeRegionStrength(region, 5900)).toBe(1);
	});

	it("ramps up and then back down monotonically", () => {
		const rising = [2000, 2500, 3000, 3400].map((t) =>
			computeRegionStrength(region, t),
		);
		const falling = [6100, 6400, 6800, 7000].map((t) =>
			computeRegionStrength(region, t),
		);
		expect(rising.slice(1).every((v, i) => v > (rising[i] ?? 0))).toBe(true);
		expect(falling.slice(1).every((v, i) => v < (falling[i] ?? 1))).toBe(true);
		expect(rising[0] ?? 0).toBeGreaterThan(0);
		expect(falling[0] ?? 1).toBeLessThan(1);
	});

	it("honours a longer authored fade-out", () => {
		expect(
			computeRegionStrength(region, 12000, { zoomOutDurationMs: 10000 }),
		).toBeGreaterThan(0);
		expect(computeRegionStrength(region, 12000)).toBe(0);
	});
});
