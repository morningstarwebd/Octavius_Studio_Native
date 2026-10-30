/**
 * recordly schema behaviour tests (part 1 of 4).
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
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

const GARBAGE: Array<[string, unknown]> = [
	["null", null],
	["undefined", undefined],
	["a string", "recordly"],
	["an empty string", ""],
	["a number", 42],
	["NaN", Number.NaN],
	["infinity", Number.POSITIVE_INFINITY],
	["true", true],
	["an array", [1, 2, 3]],
	["an empty object", {}],
	["a nested junk tree", { camera: "nope", cursor: 7, appearance: [null] }],
	[
		"null sections",
		{ camera: null, cursor: null, webcam: null, captions: null },
	],
	[
		"junk capture metadata",
		{ capture: { sourceKind: 3, captureWidth: "wide", captureHeight: null } },
	],
	[
		"junk inside sections",
		{
			camera: { regions: "many", zoomSmoothness: -4, spring: null },
			cursor: {
				size: Number.NaN,
				telemetry: {},
				style: 12,
				clickEffect: "confetti",
			},
			appearance: {
				padding: "wide",
				cropRegion: null,
				aspectRatio: "square-ish",
			},
			annotations: [{ id: 5, style: null }],
			captions: {
				cues: ["nope"],
				settings: { maxRows: -2, textColor: "hotpink" },
			},
			webcam: { size: 1e9, margin: "wide", positionPreset: "somewhere" },
			audioRegions: null,
			speedRegions: [{ speed: 0.9 }],
			clipRegions: [{ id: "c", startMs: 0, endMs: 10, speed: -1 }],
		},
	],
	[
		"out of range everywhere",
		{
			camera: {
				zoomInDurationMs: 1e9,
				zoomOutDurationMs: -100,
				connectedZoomGapMs: Number.POSITIVE_INFINITY,
				zoomMotionBlur: 12,
				zoomMotionBlurTuning: {
					maxDirectionalBlurPx: -5,
					maxRadialBlurStrength: 99,
				},
				regions: [
					{
						id: "",
						startMs: -20,
						endMs: -10,
						depth: 12,
						focus: { cx: 5, cy: -3 },
					},
				],
			},
			cursor: {
				clickBounceDuration: 1,
				clickEffectDurationMs: 20000,
				smoothing: 99,
				clickEffectOpacity: 8,
				spring: {
					stiffnessMultiplier: 0,
					dampingMultiplier: -1,
					massMultiplier: 1e6,
				},
				telemetry: [{ timeMs: "x", cx: -1, cy: 2 }],
			},
			appearance: {
				shadowIntensity: -1,
				backgroundBlur: 1e6,
				borderRadius: 1e6,
				padding: { top: 900 },
			},
		},
	],
];

function collectNumbers(value: unknown, out: number[] = []): number[] {
	if (typeof value === "number") out.push(value);
	else if (Array.isArray(value))
		for (const entry of value) collectNumbers(entry, out);
	else if (value && typeof value === "object") {
		for (const entry of Object.values(value)) collectNumbers(entry, out);
	}
	return out;
}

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

describe("parseRecordlyData robustness", () => {
	for (const [label, input] of GARBAGE) {
		it(`never throws and never leaks a non-finite number for ${label}`, () => {
			const result = parseRecordlyData(input);
			expect(result).toBeDefined();
			expect(result.data.version).toBe(1);
			expect(Array.isArray(result.data.camera.regions)).toBe(true);
			expect(Array.isArray(result.data.cursor.telemetry)).toBe(true);
			expect(collectNumbers(result.data).every(Number.isFinite)).toBe(true);
		});
	}

	it("flags junk while still returning a usable document", () => {
		const result = parseRecordlyData({ camera: "nope" });
		expect(result.ok).toBe(false);
		expect(result.issues.length).toBeGreaterThan(0);
		expect(result.issues.every((issue) => typeof issue === "string")).toBe(
			true,
		);
		expect(result.data.camera.cursorFollow).toBe(DEFAULT_CAMERA.cursorFollow);
	});

	it("accepts a clean document without complaints", () => {
		const result = parseRecordlyData(createSample());
		expect(result.issues).toEqual([]);
		expect(result.ok).toBe(true);
	});
});
