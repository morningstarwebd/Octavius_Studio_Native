/**
 * recordly schema behaviour tests (part 3 of 4).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import { type RecordlyClipData } from "../src/features/editor/recordly";
import {
	DEFAULT_APPEARANCE,
	DEFAULT_AUTO_CAPTION_SETTINGS,
	DEFAULT_CAMERA,
	DEFAULT_CURSOR,
	DEFAULT_WEBCAM_OVERLAY,
	parseRecordlyData,
	readRecordlyData,
	writeRecordlyData,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

function createSample(): RecordlyClipData {
	return {
		version: 1,
		enabled: true,
		capture: {
			sourceKind: "display",
			captureWidth: 2560,
			captureHeight: 1440,
			captureFps: 60,
			coordinateSpace: "captured-frame-normalized",
			captureClockOriginMs: 1000,
			displayId: "display-1",
		},
		camera: {
			...DEFAULT_CAMERA,
			regions: [
				{
					id: "intro",
					startMs: 1000,
					endMs: 4000,
					depth: 3,
					focus: { cx: 0.4, cy: 0.6 },
				},
				{
					id: "outro",
					startMs: 6000,
					endMs: 9000,
					depth: 5,
					focus: { cx: 0.7, cy: 0.2 },
					mode: "manual",
				},
			],
		},
		cursor: {
			...DEFAULT_CURSOR,
			clickEffect: "ripple",
			telemetry: [
				{
					timeMs: 0,
					cx: 0.2,
					cy: 0.3,
					interactionType: "move",
					cursorType: "arrow",
				},
				{
					timeMs: 1200,
					cx: 0.45,
					cy: 0.52,
					interactionType: "click",
					cursorType: "pointer",
				},
			],
		},
		appearance: {
			...DEFAULT_APPEARANCE,
			padding: { top: 30, bottom: 30, left: 40, right: 40, linked: false },
			cropRegion: { x: 0.1, y: 0.1, width: 0.8, height: 0.8 },
			aspectRatio: "16:9",
		},
		annotations: [
			{
				id: "note",
				startMs: 500,
				endMs: 2500,
				type: "text",
				content: "Hello",
				position: { x: 20, y: 30 },
				size: { width: 40, height: 10 },
				style: {
					color: "#FFFFFF",
					backgroundColor: "transparent",
					fontSize: 32,
					fontFamily: "Inter",
					fontWeight: "bold",
					fontStyle: "normal",
					textDecoration: "none",
					textAlign: "center",
					borderRadius: 8,
				},
				zIndex: 2,
			},
		],
		captions: {
			cues: [
				{
					id: "cue-1",
					startMs: 1000,
					endMs: 2000,
					text: "hello there",
					words: [
						{ text: "hello", startMs: 1000, endMs: 1500 },
						{ text: "there", startMs: 1500, endMs: 2000, leadingSpace: true },
					],
				},
			],
			settings: { ...DEFAULT_AUTO_CAPTION_SETTINGS, enabled: true, maxRows: 2 },
		},
		webcam: {
			...DEFAULT_WEBCAM_OVERLAY,
			enabled: true,
			sourcePath: "cam.mp4",
			visibleRanges: [{ startMs: 0, endMs: 5000 }],
		},
		audioRegions: [
			{
				id: "sfx",
				startMs: 1000,
				endMs: 2000,
				audioPath: "ding.mp3",
				volume: 0.8,
			},
		],
		speedRegions: [{ id: "fast", startMs: 3000, endMs: 5000, speed: 1.5 }],
		clipRegions: [
			{ id: "keep", startMs: 0, endMs: 4000, speed: 1, sourceStartMs: 250 },
		],
	} as RecordlyClipData;
}

describe("readRecordlyData", () => {
	it("returns nothing when the namespace is absent", () => {
		expect(readRecordlyData(undefined)).toBeNull();
		expect(readRecordlyData({})).toBeNull();
		expect(readRecordlyData({ src: "a.mp4", recordly: null })).toBeNull();
		expect(readRecordlyData({ recordly: "nope" })).toBeNull();
		expect(readRecordlyData({ recordly: 7 })).toBeNull();
	});

	it("reads the namespace out of a normal clip details object", () => {
		const details = {
			src: "a.mp4",
			other: { keep: true },
			recordly: createSample(),
		};
		const data = readRecordlyData(details);
		expect(data).not.toBeNull();
		expect(data?.camera.regions.map((region) => region.id)).toEqual([
			"intro",
			"outro",
		]);
	});

	it("repairs a stored payload that has drifted", () => {
		const data = readRecordlyData({
			recordly: { camera: { regions: "all" }, cursor: { size: 999 } },
		});
		expect(data?.camera.regions).toEqual([]);
		expect(data?.cursor.size).toBe(20);
	});
});

describe("writeRecordlyData round trip", () => {
	it("writes a payload that reads back identically", () => {
		const source = parseRecordlyData(createSample()).data;
		const patch = writeRecordlyData(source);
		expect(patch.recordly).toEqual(source);
		expect(parseRecordlyData(patch.recordly).data).toEqual(source);
	});

	it("is idempotent", () => {
		const once = writeRecordlyData(createSample()).recordly;
		const twice = writeRecordlyData(once).recordly;
		expect(twice).toEqual(once);
		expect(writeRecordlyData(twice).recordly).toEqual(once);
	});

	it("keeps the capture resolution that the render path depends on", () => {
		const withCapture: RecordlyClipData = {
			...parseRecordlyData(createSample()).data,
			capture: {
				sourceKind: "window",
				captureWidth: 3456,
				captureHeight: 2234,
				captureFps: 120,
				coordinateSpace: "captured-frame-normalized",
				pauseIntervals: [
					{ startMs: 1200, endMs: 2400 },
					{ startMs: 5000, endMs: 5100 },
				],
				windowTitle: "Octavius",
			},
		};
		const written = writeRecordlyData(withCapture).recordly;
		expect(written.capture).toEqual(withCapture.capture);
		expect(
			readRecordlyData({ recordly: withCapture })?.capture?.captureWidth,
		).toBe(3456);
		expect(
			readRecordlyData({ recordly: withCapture })?.capture?.pauseIntervals,
		).toEqual(withCapture.capture?.pauseIntervals);
	});

	it("drops an unusable paused-span array without losing the capture", () => {
		const data = readRecordlyData({
			recordly: {
				capture: {
					sourceKind: "display",
					captureWidth: 1920,
					captureHeight: 1080,
					coordinateSpace: "captured-frame-normalized",
					pauseIntervals: "between takes",
				},
			},
		});
		expect(data?.capture?.captureWidth).toBe(1920);
		expect(data?.capture?.pauseIntervals).toBeUndefined();
	});
});
