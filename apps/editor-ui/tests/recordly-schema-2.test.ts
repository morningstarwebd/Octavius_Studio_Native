/**
 * recordly schema behaviour tests (part 2 of 4).
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	DEFAULT_APPEARANCE,
	DEFAULT_AUTO_CAPTION_SETTINGS,
	DEFAULT_CAMERA,
	DEFAULT_CURSOR,
	DEFAULT_WEBCAM_OVERLAY,
	isZoomDepth,
	parseRecordlyData,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

describe("clamping and repair", () => {
	const repaired = (patch: Record<string, unknown>) =>
		parseRecordlyData(patch).data;

	it("pulls cursor ranges back inside their documented bounds", () => {
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, size: 100 } }).cursor.size,
		).toBe(20);
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, size: -3 } }).cursor.size,
		).toBe(0.25);
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, smoothing: 9 } }).cursor
				.smoothing,
		).toBe(2);
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, clickBounceDuration: 5 } }).cursor
				.clickBounceDuration,
		).toBe(60);
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, clickEffectDurationMs: 50 } })
				.cursor.clickEffectDurationMs,
		).toBe(120);
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, clickEffectScale: 0 } }).cursor
				.clickEffectScale,
		).toBe(0.1);
	});

	it("replaces unusable numbers with the section default", () => {
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, size: Number.NaN } }).cursor.size,
		).toBe(DEFAULT_CURSOR.size);
		expect(
			repaired({
				camera: {
					...DEFAULT_CAMERA,
					zoomInDurationMs: Number.POSITIVE_INFINITY,
				},
			}).camera.zoomInDurationMs,
		).toBe(DEFAULT_CAMERA.zoomInDurationMs);
		expect(
			repaired({ camera: { ...DEFAULT_CAMERA, zoomInDurationMs: "1200" } })
				.camera.zoomInDurationMs,
		).toBe(DEFAULT_CAMERA.zoomInDurationMs);
	});

	it("keeps a valid camera tuning block but repairs single fields", () => {
		const camera = repaired({ camera: { ...DEFAULT_CAMERA } }).camera;
		expect(camera.zoomMotionBlurTuning).toEqual(
			DEFAULT_CAMERA.zoomMotionBlurTuning,
		);
		const repairedTuning = repaired({
			camera: {
				...DEFAULT_CAMERA,
				zoomMotionBlurTuning: {
					...DEFAULT_CAMERA.zoomMotionBlurTuning,
					maxRadialBlurStrength: 9,
				},
			},
		}).camera.zoomMotionBlurTuning;
		expect(repairedTuning.maxRadialBlurStrength).toBe(2);
		expect(repairedTuning.maxDirectionalBlurPx).toBe(
			DEFAULT_CAMERA.zoomMotionBlurTuning.maxDirectionalBlurPx,
		);
	});

	it("drops junk regions instead of poisoning the camera", () => {
		expect(
			repaired({ camera: { ...DEFAULT_CAMERA, regions: [null] } }).camera
				.regions,
		).toEqual([]);
		const repairedRegion = repaired({
			camera: {
				...DEFAULT_CAMERA,
				regions: [
					{
						id: "",
						startMs: Number.NaN,
						endMs: 4000,
						depth: 12,
						focus: { cx: 5, cy: -3 },
					},
				],
			},
		}).camera.regions;
		expect(repairedRegion).toHaveLength(1);
		expect(repairedRegion[0]).toMatchObject({
			id: "zoom",
			startMs: 0,
			endMs: 4000,
			depth: 3,
			focus: { cx: 1, cy: 0 },
		});
	});

	it("clamps spring multipliers into the safe band", () => {
		const spring = repaired({
			camera: {
				...DEFAULT_CAMERA,
				spring: {
					stiffnessMultiplier: 0,
					dampingMultiplier: -1,
					massMultiplier: 1e6,
				},
			},
		}).camera.spring;
		expect(spring).toEqual({
			stiffnessMultiplier: 0.25,
			dampingMultiplier: 0.25,
			massMultiplier: 3,
		});
	});

	it("repairs appearance, padding and aspect ratio", () => {
		const appearance = repaired({
			appearance: {
				...DEFAULT_APPEARANCE,
				padding: { ...DEFAULT_APPEARANCE.padding, top: 900 },
				aspectRatio: "wat",
			},
		}).appearance;
		expect(appearance.padding.top).toBe(250);
		expect(appearance.aspectRatio).toBe("native");
		expect(
			repaired({ appearance: { ...DEFAULT_APPEARANCE, aspectRatio: "21:9" } })
				.appearance.aspectRatio,
		).toBe("21:9");
		// Each crop component is clamped to 0..1 independently, so an inverted
		// height collapses to a zero-thickness crop instead of being rejected.
		expect(
			repaired({
				appearance: {
					...DEFAULT_APPEARANCE,
					cropRegion: { x: 0.4, y: 0, width: 2, height: -1 },
				},
			}).appearance.cropRegion,
		).toEqual({
			x: 0.4,
			y: 0,
			width: 1,
			height: 0,
		});
	});

	it("falls back for unknown enums rather than rejecting the document", () => {
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, clickEffect: "confetti" } })
				.cursor.clickEffect,
		).toBe("none");
		expect(
			repaired({ camera: { ...DEFAULT_CAMERA, zoomInEasing: "bouncy" } }).camera
				.zoomInEasing,
		).toBe("recordly");
		expect(
			repaired({
				camera: {
					...DEFAULT_CAMERA,
					zoomInEasing: DEFAULT_CAMERA.zoomInEasing,
				},
			}).camera.connectedZoomEasing,
		).toBe(DEFAULT_CAMERA.connectedZoomEasing);
		expect(
			repaired({
				webcam: { ...DEFAULT_WEBCAM_OVERLAY, positionPreset: "middle" },
			}).webcam.positionPreset,
		).toBe("bottom-right");
	});

	it("normalises colours and rejects malformed ones", () => {
		expect(
			repaired({ cursor: { ...DEFAULT_CURSOR, clickEffectColor: "#abc" } })
				.cursor.clickEffectColor,
		).toBe("#AABBCC");
		expect(
			repaired({
				captions: {
					cues: [],
					settings: { ...DEFAULT_AUTO_CAPTION_SETTINGS, textColor: "hotpink" },
				},
			}).captions.settings.textColor,
		).toBe("#FFFFFF");
	});

	it("keeps only speeds the region union allows", () => {
		// 1x is deliberately not a legal region speed, so an out-of-union value
		// repairs to the module default (1.5x) rather than to normal playback.
		expect(
			repaired({
				speedRegions: [{ id: "s", startMs: 0, endMs: 100, speed: 0.9 }],
			}).speedRegions,
		).toEqual([{ id: "s", startMs: 0, endMs: 100, speed: 1.5 }]);
		const valid = repaired({
			speedRegions: [{ id: "s", startMs: 0, endMs: 100, speed: 1.25 }],
		});
		expect(valid.speedRegions[0]?.speed).toBe(1.25);
	});

	it("repairs a clip region speed into the legal range", () => {
		const clipRegions = repaired({
			clipRegions: [{ id: "c", startMs: 0, endMs: 1000, speed: -1 }],
		}).clipRegions;
		expect(clipRegions[0]?.speed).toBe(0.0625);
		expect(
			repaired({
				clipRegions: [{ id: "c", startMs: 0, endMs: 1000, speed: 9000 }],
			}).clipRegions[0]?.speed,
		).toBe(8);
	});

	it("recognises the documented zoom depths only", () => {
		expect([1, 2, 3, 4, 5, 6].every(isZoomDepth)).toBe(true);
		expect([0, 7, 2.5, -1].every(isZoomDepth)).toBe(false);
	});

	it("repairs capture provenance in place instead of discarding the clip", () => {
		const data = parseRecordlyData({
			capture: {
				sourceKind: "elevator",
				captureWidth: -800,
				captureHeight: Number.NaN,
				captureFps: "lots",
				coordinateSpace: "screen-normalized",
				windowTitle: 42,
			},
		}).data;
		expect(data.capture).toMatchObject({
			sourceKind: "display",
			captureWidth: 0,
			captureHeight: 0,
			// An unusable frame rate reads back as "unknown" (falsy) so callers can
			// still fall back to their own default.
			captureFps: 0,
			coordinateSpace: "captured-frame-normalized",
		});
		expect(data.capture?.windowTitle).toBeUndefined();
		expect(data.camera).toEqual(DEFAULT_CAMERA);
	});

	it("leaves capture absent when the clip never had one", () => {
		expect("capture" in parseRecordlyData({}).data).toBe(false);
		expect(parseRecordlyData({}).data.capture).toBeUndefined();
	});
});
