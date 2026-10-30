/**
 * recordly schema behaviour tests (part 4 of 4).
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
	parseRecordlyData,
} from "../src/features/editor/recordly";
import { expect } from "./helpers/expect";

describe("partial payloads", () => {
	it("normalise to the same document as the fully spelled-out equivalent", () => {
		expect(parseRecordlyData({}).data).toEqual(
			parseRecordlyData({
				version: 1,
				enabled: true,
				camera: DEFAULT_CAMERA,
				cursor: DEFAULT_CURSOR,
				appearance: DEFAULT_APPEARANCE,
				annotations: [],
				captions: { cues: [], settings: DEFAULT_AUTO_CAPTION_SETTINGS },
				webcam: DEFAULT_WEBCAM_OVERLAY,
				audioRegions: [],
				speedRegions: [],
				clipRegions: [],
			}).data,
		);

		const partial = parseRecordlyData({ camera: { zoomSmoothness: 0.9 } }).data;
		const full = parseRecordlyData({
			camera: { ...DEFAULT_CAMERA, zoomSmoothness: 0.9 },
		}).data;
		expect(partial).toEqual(full);
		expect(partial.camera.zoomSmoothness).toBe(0.9);
		expect(partial.cursor).toEqual(DEFAULT_CURSOR);
	});

	it("keeps every section when only one is supplied", () => {
		const result = parseRecordlyData({
			cursor: { ...DEFAULT_CURSOR, enabled: false },
		}).data;
		expect(result.cursor.enabled).toBe(false);
		expect(result.camera).toEqual(DEFAULT_CAMERA);
		expect(result.webcam).toEqual(DEFAULT_WEBCAM_OVERLAY);
		expect(result.captions.settings).toEqual(DEFAULT_AUTO_CAPTION_SETTINGS);
	});
});
