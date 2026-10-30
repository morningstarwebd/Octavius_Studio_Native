/**
 * Validation and normalisation for `clip.details.recordly`.
 *
 * Old or partial projects must open safely. Every field has a documented
 * default; invalid values are replaced, never allowed to poison evaluation.
 *
 * The branch schemas live in the `schema-primitives`, `schema-visual` and
 * `schema-content` sibling modules; this file is the public entry point.
 */

import { z } from "zod";
import {
	DEFAULT_APPEARANCE,
	DEFAULT_AUTO_CAPTION_SETTINGS,
	DEFAULT_CAMERA,
	DEFAULT_CURSOR,
	DEFAULT_WEBCAM_OVERLAY,
	ZOOM_DEPTH_SCALES,
} from "./defaults";
import {
	annotationSchema,
	audioRegionSchema,
	autoCaptionSchema,
	captionCueSchema,
	captureSchema,
	clipRegionSchema,
	speedRegionSchema,
	webcamSchema,
} from "./schema-content";
import {
	appearanceSchema,
	cameraSchema,
	cursorSchema,
} from "./schema-visual";
import type { RecordlyClipData, ZoomDepth } from "./types";

export const recordlySchema = z.object({
	version: z.literal(1).catch(1),
	enabled: z.boolean().catch(true),
	capture: captureSchema,
	camera: cameraSchema.default(DEFAULT_CAMERA),
	cursor: cursorSchema.default(DEFAULT_CURSOR),
	appearance: appearanceSchema.default(DEFAULT_APPEARANCE),
	annotations: z.array(annotationSchema).catch([]),
	captions: z
		.object({
			cues: z.array(captionCueSchema).catch([]),
			settings: autoCaptionSchema.default(DEFAULT_AUTO_CAPTION_SETTINGS),
		})
		.default({ cues: [], settings: DEFAULT_AUTO_CAPTION_SETTINGS }),
	webcam: webcamSchema.default(DEFAULT_WEBCAM_OVERLAY),
	audioRegions: z.array(audioRegionSchema).catch([]),
	speedRegions: z.array(speedRegionSchema).catch([]),
	clipRegions: z.array(clipRegionSchema).catch([]),
});

export type RecordlyParseResult = {
	data: RecordlyClipData;
	ok: boolean;
	issues: string[];
};

/** Parse a value into a safe `RecordlyClipData`. Never throws. */
export function parseRecordlyData(value: unknown): RecordlyParseResult {
	const parsed = recordlySchema.safeParse(value);
	if (parsed.success) {
		return { data: parsed.data as RecordlyClipData, ok: true, issues: [] };
	}
	const fallback = recordlySchema.parse({});
	return {
		data: fallback as RecordlyClipData,
		ok: false,
		issues: parsed.error.issues.map(
			(issue) => `${issue.path.join(".")}: ${issue.message}`,
		),
	};
}

/** Read the namespaced data from a clip's `details`. */
export function readRecordlyData(
	details: Record<string, unknown> | undefined,
): RecordlyClipData | null {
	const raw = details?.recordly;
	if (raw == null || typeof raw !== "object") return null;
	return parseRecordlyData(raw).data;
}

/** Build the namespaced patch for `updateDetails`. */
export function writeRecordlyData(data: RecordlyClipData): {
	recordly: RecordlyClipData;
} {
	return { recordly: parseRecordlyData(data).data };
}

export function isZoomDepth(value: number): value is ZoomDepth {
	return value in ZOOM_DEPTH_SCALES;
}
