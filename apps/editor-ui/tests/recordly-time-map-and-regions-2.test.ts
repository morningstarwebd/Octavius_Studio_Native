/**
 * recordly time-map-and-regions behaviour tests (part 2 of 3).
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
	CHAINED_ZOOM_PAN_GAP_MS,
	DEFAULT_CAMERA,
	clipsToTrims,
	closeClipGaps,
	extendAutoFullTrackClip,
	findClipAtTimelineTime,
	findDominantRegion,
	formatClipSpeedLabel,
	getTimelineDurationMs,
	mapClipSequenceTime,
	mapSourceTimeToTimelineTime,
	packClipSequence,
	planClipSpeedChange,
	reorderClipSequence,
	rippleRegionAnchors,
	rippleRegions,
	trimsToClips,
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

const CAMERA = { ...DEFAULT_CAMERA, connectZooms: false };

describe("dominant region resolution", () => {
	it("reports nothing when the camera has no regions", () => {
		expect(findDominantRegion([], 3000, DEFAULT_CAMERA)).toEqual({
			region: null,
			strength: 0,
			blendedScale: null,
			transition: null,
		});
	});

	it("prefers the stronger region and breaks ties on the later in-point", () => {
		const pair = [
			zoomRegion("first", 1000, 4000),
			zoomRegion("second", 2000, 5000),
		];
		expect(findDominantRegion(pair, 3600, CAMERA).region?.id).toBe("second");
		expect(
			findDominantRegion([...pair].reverse(), 3600, CAMERA).region?.id,
		).toBe("second");
		const depthSplit = [
			zoomRegion("deep", 1000, 5000, 6),
			zoomRegion("flat", 1000, 5000, 1),
		];
		expect(findDominantRegion(depthSplit, 3000, CAMERA).strength).toBe(1);
	});

	it("clamps the winner's focus without editing the stored region", () => {
		const regions = [zoomRegion("wide", 1000, 5000, 6, { cx: 0.02, cy: 0.98 })];
		expect(findDominantRegion(regions, 3000, CAMERA).region?.focus).toEqual({
			cx: 0.1,
			cy: 0.9,
		});
		expect(regions[0]?.focus).toEqual({ cx: 0.02, cy: 0.98 });
	});

	it("hands off between connected zooms at the transition start", () => {
		const regions = [zoomRegion("a", 1000, 4000), zoomRegion("b", 4300, 7000)];
		expect(findDominantRegion(regions, 4499, DEFAULT_CAMERA)).toMatchObject({
			region: { id: "a" },
			strength: 1,
		});
		expect(findDominantRegion(regions, 4500, DEFAULT_CAMERA)).toMatchObject({
			region: { id: "b" },
			strength: 1,
		});
	});

	it("only bridges gaps up to the chained-pan window", () => {
		const inside = [zoomRegion("a", 1000, 4000), zoomRegion("b", 5350, 9000)];
		expect(findDominantRegion(inside, 5360, DEFAULT_CAMERA)).toMatchObject({
			region: { id: "b" },
			strength: 1,
		});
		const outside = [
			zoomRegion("a", 1000, 4000),
			zoomRegion("b", 4000 + CHAINED_ZOOM_PAN_GAP_MS + 1, 9000),
		];
		expect(
			findDominantRegion(outside, 5360, DEFAULT_CAMERA).strength,
		).toBeLessThan(0.5);
	});
});

describe("clip sequence packing", () => {
	it("keeps in-points while closing gaps in authored order", () => {
		expect(
			packClipSequence([clip("a", 0, 1000, 1, 500), clip("b", 5000, 6500)]),
		).toEqual([
			{ id: "a", startMs: 0, endMs: 1000, speed: 1, sourceStartMs: 500 },
			{ id: "b", startMs: 1000, endMs: 2500, speed: 1, sourceStartMs: 5000 },
		]);
		expect(
			closeClipGaps([clip("b", 5000, 6500), clip("a", 0, 1000)]).map(
				(c) => c.id,
			),
		).toEqual(["a", "b"]);
		expect(packClipSequence([])).toEqual([]);
		expect(getTimelineDurationMs([], 5000)).toBe(5000);
		expect(
			getTimelineDurationMs(
				[clip("a", 0, 1000), clip("b", 4000, 9400.4)],
				20000,
			),
		).toBe(9400);
		expect(getTimelineDurationMs([clip("a", 0, -500)], 20000)).toBe(0);
	});

	it("moves a region by sequence index and repacks", () => {
		const three = [
			clip("a", 0, 1000),
			clip("b", 1000, 2000),
			clip("c", 2000, 3000),
		];
		expect(
			reorderClipSequence(three, "c", 0).map((c) => [c.id, c.startMs, c.endMs]),
		).toEqual([
			["c", 0, 1000],
			["a", 1000, 2000],
			["b", 2000, 3000],
		]);
		expect(reorderClipSequence([clip("a", 0, 1000)], "ghost", 0)).toEqual([
			clip("a", 0, 1000),
		]);
	});

	it("maps timeline anchors through a sequence edit", () => {
		const before = [clip("a", 0, 1000, 1, 100), clip("b", 1000, 3000, 1, 1100)];
		const after = [clip("a", 0, 1000, 1, 100), clip("b", 1000, 2500, 1, 1100)];
		expect(mapClipSequenceTime(1500, before, after)).toBe(1500);
		// Content past the last kept frame keeps its distance from the sequence end.
		expect(mapClipSequenceTime(3500, before, after)).toBe(3000);
		expect(
			mapClipSequenceTime(2500, before, [clip("a", 0, 1000, 1, 100)]),
		).toBe(1000);
		expect(mapClipSequenceTime(2500, [], after)).toBe(2500);
	});

	it("keeps imported audio durations while rippling the anchor", () => {
		const before = [clip("a", 0, 2000)];
		const after = [clip("a", 0, 1000)];
		const shifted = rippleRegionAnchors(
			[{ startMs: 1500, endMs: 2500, label: "music" }],
			before,
			after,
		);
		expect(shifted).toEqual([{ startMs: 1000, endMs: 2000, label: "music" }]);
		expect(rippleRegionAnchors([], before, after)).toEqual([]);
	});

	it("keeps only the footage an effect still covers", () => {
		const before = [clip("a", 0, 1000), clip("b", 1000, 2000)];
		const after = [clip("a", 0, 1000)];
		expect(
			rippleRegions([{ startMs: 200, endMs: 800 }], before, after),
		).toEqual([{ startMs: 200, endMs: 800 }]);
		expect(
			rippleRegions([{ startMs: 1200, endMs: 1800 }], before, after),
		).toEqual([]);
		expect(findClipAtTimelineTime(1200, before)?.id).toBe("b");
		expect(findClipAtTimelineTime(9999, before)).toBeNull();
	});

	it("converts kept segments into gaps and back", () => {
		const trims = clipsToTrims(
			[clip("a", 0, 1000, 1, 1000), clip("b", 2000, 3000, 1, 4000)],
			6000,
		);
		expect(trims).toEqual([
			{ id: "trim-gap-1", startMs: 0, endMs: 1000 },
			{ id: "trim-gap-2", startMs: 2000, endMs: 4000 },
			{ id: "trim-gap-3", startMs: 5000, endMs: 6000 },
		]);
		expect(trimsToClips(trims, 6000).map((c) => [c.startMs, c.endMs])).toEqual([
			[1000, 2000],
			[4000, 5000],
		]);
		expect(trimsToClips([], 4000)).toEqual([clip("clip-1", 0, 4000)]);
		expect(clipsToTrims([], 4000)).toEqual([]);
	});

	it("maps source time inside a region and to the nearest edge outside it", () => {
		const doubled = [clip("a", 0, 1000, 2, 1000)];
		expect(mapSourceTimeToTimelineTime(1500, doubled)).toBe(250);
		expect(mapSourceTimeToTimelineTime(11000, doubled)).toBe(1000);
		expect(
			mapSourceTimeToTimelineTime(1500, [clip("a", 0, 1000, 1, 1000)]),
		).toBe(500);
		expect(mapSourceTimeToTimelineTime(1500, [])).toBe(1500);
		const clips = [clip("a", 0, 1000, 1, 5000), clip("b", 1000, 3000, 1, 7000)];
		expect(mapSourceTimeToTimelineTime(5000, clips)).toBe(0);
		expect(mapSourceTimeToTimelineTime(6900, clips)).toBe(1000);
		expect(mapSourceTimeToTimelineTime(100, clips)).toBe(0);
	});
});

describe("speed changes on a clip region", () => {
	it("labels only the speeds that actually change playback", () => {
		expect(formatClipSpeedLabel(2)).toBe("2x");
		expect(formatClipSpeedLabel(1.25)).toBe("1.25x");
		expect(
			[1, 0, -2, Number.NaN].every((s) => formatClipSpeedLabel(s) === null),
		).toBe(true);
	});

	it("refuses a plan that would collide with the following region", () => {
		const plan = planClipSpeedChange({
			clipRegions: [clip("a", 0, 1000), clip("b", 1200, 2000)],
			zoomRegions: [],
			selectedClipId: "a",
			speed: 0.25,
		});
		expect(plan).toEqual({ blockedReason: "clip-overlap" });
	});

	it("refuses a plan that stretches a zoom onto the next one", () => {
		const base = {
			clipRegions: [clip("a", 0, 2000)],
			zoomRegions: [zoomRegion("z1", 500, 1500), zoomRegion("z2", 2200, 2800)],
			selectedClipId: "a",
		};
		expect(planClipSpeedChange({ ...base, speed: 0.25 })).toEqual({
			blockedReason: "zoom-overlap",
		});
		const allowed = planClipSpeedChange({ ...base, speed: 2 }) as {
			zoomRegions: ZoomRegion[];
		};
		expect(allowed.zoomRegions.map((z) => [z.startMs, z.endMs])).toEqual([
			[250, 750],
			[2200, 2800],
		]);
	});

	it("rescales the region and its zooms together", () => {
		const plan = planClipSpeedChange({
			clipRegions: [clip("a", 0, 2000)],
			zoomRegions: [zoomRegion("z1", 500, 1000)],
			selectedClipId: "a",
			speed: 2,
		}) as { clipRegions: ClipRegion[]; zoomRegions: ZoomRegion[] };
		expect(plan.clipRegions[0]).toMatchObject({
			id: "a",
			speed: 2,
			endMs: 1000,
		});
		expect(plan.zoomRegions[0]).toMatchObject({
			id: "z1",
			startMs: 250,
			endMs: 500,
		});
	});

	it("rejects a nonsensical request outright", () => {
		const base = {
			clipRegions: [clip("a", 0, 2000)],
			zoomRegions: [] as ZoomRegion[],
		};
		expect(
			planClipSpeedChange({ ...base, selectedClipId: "", speed: 2 }),
		).toBeNull();
		expect(
			planClipSpeedChange({ ...base, selectedClipId: "a", speed: 0 }),
		).toBeNull();
		expect(
			planClipSpeedChange({ ...base, selectedClipId: "ghost", speed: 2 }),
		).toBeNull();
	});

	it("grows a lone auto-generated full-track clip and nothing else", () => {
		const auto = [clip("auto-1", 0, 5000)];
		expect(extendAutoFullTrackClip(auto, "auto-1", 5000, 8000)).toEqual([
			clip("auto-1", 0, 8000),
		]);
		expect(extendAutoFullTrackClip(auto, "auto-1", 5000, 4000)).toBeNull();
		expect(extendAutoFullTrackClip(auto, null, 5000, 8000)).toBeNull();
		expect(extendAutoFullTrackClip(auto, "auto-1", null, 8000)).toBeNull();
		expect(
			extendAutoFullTrackClip(
				[clip("auto-1", 0, 5000, 2)],
				"auto-1",
				5000,
				8000,
			),
		).toBeNull();
		expect(
			extendAutoFullTrackClip([clip("other", 0, 5000)], "auto-1", 5000, 8000),
		).toBeNull();
		expect(extendAutoFullTrackClip([], "auto-1", 5000, 8000)).toBeNull();
	});
});
