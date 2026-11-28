/**
 * Pure contract tests for the FilmCraft-adopted Source Monitor helpers.
 * Run with: node --import tsx --test tests/source-monitor-model.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	addSourceMarker,
	buildWaveformPeaks,
	clampFramePosition,
	clampSourceFrame,
	displayedResolution,
	effectiveZoom,
	formatSourceTimecode,
	frameMarkers,
	isUsableInOut,
	markerInterval,
	moveGuide,
	peakAtFraction,
	removeSourceMarker,
	selectedDurationFrames,
	upsertGuide,
	zoomLabel,
	type SourceGuide,
	type SourceMarker,
} from "../src/features/editor/panels/source-monitor-model";
import {
	planRippleShift,
	planRippleSplits,
	sequencePlayheadMs,
	sourceRangeMs,
} from "../src/features/editor/panels/source-monitor-edit";

test("zoom labels keep Fit explicit and format percentages", () => {
	assert.equal(zoomLabel(null), "Fit");
	assert.equal(zoomLabel(1), "100%");
	assert.equal(zoomLabel(0.25), "25%");
	assert.equal(zoomLabel(16), "1600%");
});

test("effective zoom fits inside the viewport and honours explicit levels", () => {
	const fit = effectiveZoom(null, { width: 1920, height: 1080 }, { width: 960, height: 540 });
	assert.equal(fit, 0.5);
	assert.equal(effectiveZoom(2, { width: 1920, height: 1080 }, { width: 960, height: 540 }), 2);
	assert.equal(effectiveZoom(null, null, { width: 960, height: 540 }), 1);
});

test("preview resolution picks playback while playing unless high quality", () => {
	assert.equal(displayedResolution(true, "quarter", "full", false), "quarter");
	assert.equal(displayedResolution(true, "quarter", "full", true), "full");
	assert.equal(displayedResolution(false, "quarter", "half", false), "half");
});

test("source markers stay sorted and keep caller-supplied identity", () => {
	const a: SourceMarker = { id: "m1", frame: 40, label: "Marker 1", color: "#facc15" };
	const b: SourceMarker = { id: "m2", frame: 10, label: "Marker 2", color: "#4ade80" };
	assert.deepEqual(
		addSourceMarker([a], b).map((m) => m.id),
		["m2", "m1"],
	);
	assert.deepEqual(removeSourceMarker([a, b], "m1").map((m) => m.id), ["m2"]);
});

test("guides clamp to media pixels and drop outside the picture", () => {
	const guides: SourceGuide[] = [
		{ id: "g1", orientation: "vertical", framePx: 40 },
		{ id: "g2", orientation: "horizontal", framePx: 10 },
	];
	assert.equal(clampFramePosition(-5, 100), 0);
	assert.equal(upsertGuide(guides, { id: "g3", orientation: "vertical", framePx: 500 }, 100)[2].framePx, 100);
	assert.deepEqual(moveGuide(guides, "g1", 200, 100), [{ id: "g2", orientation: "horizontal", framePx: 10 }]);
	assert.equal(moveGuide(guides, "g1", 55, 100).find((g) => g.id === "g1")?.framePx, 55);
});

test("waveform peaks bucket finite samples and clamp hostile values", () => {
	const peaks = buildWaveformPeaks([0, 1, -1, Number.NaN, 4, -4], 3);
	assert.deepEqual(peaks, [
		{ min: 0, max: 1 },
		{ min: -1, max: 0 },
		{ min: -1, max: 1 },
	]);
	assert.deepEqual(peakAtFraction(peaks, 0.5), { min: -1, max: 0 });
	assert.equal(peakAtFraction([], 0.5), null);
});

test("frame ladder mirrors donor max(1, floor(total/20))", () => {
	assert.equal(markerInterval(100), 5);
	assert.equal(markerInterval(0), 1);
	assert.deepEqual(frameMarkers(10), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
	assert.deepEqual(frameMarkers(100).slice(0, 3), [0, 5, 10]);
});

test("timecode and in/out duration match the source frame basis", () => {
	assert.equal(formatSourceTimecode(30, 30), "00:00:01:00");
	assert.equal(formatSourceTimecode(-2, 30), "00:00:00:00");
	assert.equal(clampSourceFrame(120, 100), 100);
	assert.equal(selectedDurationFrames(100, 20, 40), 21);
	assert.equal(selectedDurationFrames(100, null, null), 100);
	assert.equal(isUsableInOut(20, 40), true);
	assert.equal(isUsableInOut(40, 40), false);
});

test("source range rejects inverted marks or marks beyond media", () => {
	assert.deepEqual(sourceRangeMs(10000, 20, 40, 30), {
		sourceInMs: (20 / 30) * 1000,
		sourceOutMs: (40 / 30) * 1000,
		durationMs: (20 / 30) * 1000,
	});
	assert.ok("error" in sourceRangeMs(10000, 40, 20, 30));
	assert.ok("error" in sourceRangeMs(10000, null, 400, 30));
});

test("ripple splits straddling clips and shifts only followers", () => {
	const clips = {
		before: { id: "before", display: { from: 0, to: 1000 }, trackId: "v1" },
		straddle: { id: "straddle", display: { from: 500, to: 2000 }, trackId: "v1" },
		after: { id: "after", display: { from: 2000, to: 3000 }, trackId: "v1" },
	} as any;
	const splits = planRippleSplits(clips, ["inserted"], 1200);
	assert.deepEqual(splits.map((c) => c.type), ["SPLIT_CLIP"]);
	assert.equal((splits[0] as any).payload.clipId, "straddle");

	const fresh = {
		...clips,
		straddle: { ...clips.straddle, display: { from: 500, to: 1200 } },
		tail: { id: "tail", display: { from: 1200, to: 2000 }, trackId: "v1" },
		inserted: { id: "inserted", display: { from: 1200, to: 1400 }, trackId: "v1" },
	} as any;
	const shifts = planRippleShift(fresh, ["inserted"], 1200, 200);
	assert.deepEqual(shifts.map((c) => c.type), ["MOVE_CLIP", "MOVE_CLIP"]);
	assert.equal((shifts[0] as any).payload.newStart, 1400);
	assert.equal((shifts[1] as any).payload.newStart, 2200);
});

test("sequence playhead rejects non-finite values", () => {
	assert.equal(sequencePlayheadMs({ ui: { playheadTime: 1500 } } as any), 1500);
	assert.equal(sequencePlayheadMs({ ui: { playheadTime: Number.NaN } } as any), null);
});
