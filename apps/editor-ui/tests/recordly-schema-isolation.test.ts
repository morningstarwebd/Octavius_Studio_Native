/**
 * RC-3: one malformed Recordly settings section must not reset the whole
 * document. Each section falls back to ITS defaults, valid siblings
 * survive, and the corruption is reported in `issues`.
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import {
	DEFAULT_CAMERA,
	DEFAULT_CURSOR,
	parseRecordlyData,
	readRecordlyData,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

describe("RC-3 section isolation", () => {
	it("required scenario: malformed camera keeps cursor.size and reports the camera issue", () => {
		const result = parseRecordlyData({ camera: "x", cursor: { size: 9 } });
		expect(result.data.camera).toEqual(DEFAULT_CAMERA);
		expect(result.data.cursor.size).toBe(9);
		expect(result.ok).toBe(false);
		expect(result.issues.some((i) => i.startsWith("camera:"))).toBe(true);
	});

	it("absent fields are defaults, not issues", () => {
		const result = parseRecordlyData({});
		expect(result.ok).toBe(true);
		expect(result.issues).toEqual([]);
		expect(result.data.camera).toEqual(DEFAULT_CAMERA);
		expect(result.data.cursor).toEqual(DEFAULT_CURSOR);
		// Absent capture stays absent (optional provenance).
		expect(result.data.capture).toBeUndefined();
	});

	it("wrong-type nested objects isolate to their sub-object", () => {
		const result = parseRecordlyData({
			camera: { spring: "x", zoomInDurationMs: 500 },
			appearance: { padding: 42, borderRadius: 33 },
			cursor: { customAssetRef: 12, size: 7 },
		});
		// Valid fields in the same sections survive.
		expect(result.data.camera.zoomInDurationMs).toBe(500);
		expect(result.data.appearance.borderRadius).toBe(33);
		expect(result.data.cursor.size).toBe(7);
		// Malformed sub-objects take their defaults.
		expect(result.data.camera.spring).toEqual(DEFAULT_CAMERA.spring);
		expect(result.data.cursor.customAssetRef).toBeUndefined();
		// Each malformed path is named.
		expect(result.issues.some((i) => i.startsWith("camera.spring:"))).toBe(true);
		expect(result.issues.some((i) => i.startsWith("appearance.padding:"))).toBe(true);
		expect(result.issues.some((i) => i.startsWith("cursor.customAssetRef:"))).toBe(true);
		expect(result.ok).toBe(false);
	});

	it("junk padding.linked drops only that field (mirrors Rust parse_padding)", () => {
		const result = parseRecordlyData({
			appearance: { padding: { linked: "yes", top: 99 } },
		});
		expect(result.data.appearance.padding.top).toBe(99);
		expect(result.data.appearance.padding.linked).toBeUndefined();
		expect(result.issues.some((i) => i.startsWith("appearance.padding.linked:"))).toBe(true);
	});

	it("a malformed section never resets enabled or sibling sections", () => {
		const result = parseRecordlyData({
			enabled: false,
			appearance: "nope",
			camera: { zoomInDurationMs: 250 },
		});
		expect(result.data.enabled).toBe(false);
		expect(result.data.camera.zoomInDurationMs).toBe(250);
		expect(result.issues.some((i) => i.startsWith("appearance:"))).toBe(true);
	});

	it("a valid complete configuration parses clean with no issues", () => {
		const result = parseRecordlyData({
			enabled: true,
			camera: { zoomInDurationMs: 250, zoomSmoothness: 0.75 },
			cursor: { size: 12 },
			appearance: { borderRadius: 20 },
		});
		expect(result.ok).toBe(true);
		expect(result.issues).toEqual([]);
		expect(result.data.camera.zoomInDurationMs).toBe(250);
		expect(result.data.camera.zoomSmoothness).toBe(0.75);
		expect(result.data.cursor.size).toBe(12);
		expect(result.data.appearance.borderRadius).toBe(20);
	});

	it("readRecordlyData reports corruption once per distinct issue set", () => {
		const warnings: string[] = [];
		const originalWarn = console.warn;
		console.warn = (...args: unknown[]) => {
			warnings.push(args.map(String).join(" "));
		};
		try {
			const details = { recordly: { camera: "x", cursor: { size: 9 } } };
			const first = readRecordlyData(details);
			const second = readRecordlyData(details);
			expect(first?.cursor.size).toBe(9);
			expect(second?.cursor.size).toBe(9);
			expect(warnings.length).toBe(1);
			expect(warnings[0]).toContain("camera:");
			// A different corruption warns again.
			readRecordlyData({ recordly: { appearance: 42 } });
			expect(warnings.length).toBe(2);
			expect(warnings[1]).toContain("appearance:");
		} finally {
			console.warn = originalWarn;
		}
	});
});
