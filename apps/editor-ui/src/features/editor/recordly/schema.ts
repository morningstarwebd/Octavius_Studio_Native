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
	// RC-3: per-section `.catch` (NOT `.default`) — a present-but-malformed
	// section falls back to ITS OWN defaults while valid sibling sections
	// survive. `.default()` only fires for absent keys, so one junk
	// section used to fail the root parse and reset the whole document.
	capture: captureSchema.catch(undefined),
	camera: cameraSchema.catch(DEFAULT_CAMERA),
	cursor: cursorSchema.catch(DEFAULT_CURSOR),
	appearance: appearanceSchema.catch(DEFAULT_APPEARANCE),
	annotations: z.array(annotationSchema).catch([]),
	captions: z
		.object({
			cues: z.array(captionCueSchema).catch([]),
			settings: autoCaptionSchema.catch(DEFAULT_AUTO_CAPTION_SETTINGS),
		})
		.catch({ cues: [], settings: DEFAULT_AUTO_CAPTION_SETTINGS }),
	webcam: webcamSchema.catch(DEFAULT_WEBCAM_OVERLAY),
	audioRegions: z.array(audioRegionSchema).catch([]),
	speedRegions: z.array(speedRegionSchema).catch([]),
	clipRegions: z.array(clipRegionSchema).catch([]),
});

export type RecordlyParseResult = {
	data: RecordlyClipData;
	ok: boolean;
	issues: string[];
};

/**
 * RC-3 issue collection. Zod `.catch()` fallbacks swallow the underlying
 * errors silently, so section-level corruption is detected explicitly
 * here — the same paths and wording the Rust mirror (`collect_recordly_issues`)
 * reports. Only PRESENT-but-malformed values are issues; absent sections
 * are defaults, not errors.
 */
export function collectRecordlyIssues(value: unknown): string[] {
	const kindOf = (v: unknown): string =>
		v === null ? "null" : Array.isArray(v) ? "array" : typeof v;
	const asSection = (
		issues: string[],
		path: string,
		v: unknown,
	): Record<string, unknown> | null => {
		if (v === undefined) return null;
		if (typeof v !== "object" || v === null || Array.isArray(v)) {
			issues.push(`${path}: expected object, got ${kindOf(v)} — replaced with defaults`);
			return null;
		}
		return v as Record<string, unknown>;
	};
	if (typeof value !== "object" || value === null || Array.isArray(value)) {
		return [`recordly: expected object, got ${kindOf(value)} — replaced with defaults`];
	}
	const root = value as Record<string, unknown>;
	const issues: string[] = [];
	asSection(issues, "capture", root.capture);
	const camera = asSection(issues, "camera", root.camera);
	if (camera) {
		asSection(issues, "camera.spring", camera.spring);
		asSection(issues, "camera.zoomMotionBlurTuning", camera.zoomMotionBlurTuning);
	}
	const cursor = asSection(issues, "cursor", root.cursor);
	if (cursor) {
		asSection(issues, "cursor.spring", cursor.spring);
		const ref = cursor.customAssetRef;
		if (ref !== undefined && ref !== null && typeof ref !== "string") {
			issues.push(
				`cursor.customAssetRef: expected string or null, got ${kindOf(ref)} — replaced with defaults`,
			);
		}
	}
	const appearance = asSection(issues, "appearance", root.appearance);
	if (appearance) {
		const padding = asSection(issues, "appearance.padding", appearance.padding);
		asSection(issues, "appearance.cropRegion", appearance.cropRegion);
		if (
			padding &&
			padding.linked !== undefined &&
			typeof padding.linked !== "boolean"
		) {
			issues.push(
				`appearance.padding.linked: expected boolean — replaced with defaults`,
			);
		}
	}
	const captions = asSection(issues, "captions", root.captions);
	if (captions) asSection(issues, "captions.settings", captions.settings);
	const webcam = asSection(issues, "webcam", root.webcam);
	if (webcam) {
		asSection(issues, "webcam.cropRegion", webcam.cropRegion);
		const vr = webcam.visibleRanges;
		if (
			vr !== undefined &&
			(!Array.isArray(vr) ||
				vr.some((i) => typeof i !== "object" || i === null || Array.isArray(i)))
		) {
			issues.push(
				`webcam.visibleRanges: expected array of objects — replaced with defaults`,
			);
		}
	}
	return issues;
}

/** Parse a value into a safe `RecordlyClipData`. Never throws. */
export function parseRecordlyData(value: unknown): RecordlyParseResult {
	const issues = collectRecordlyIssues(value);
	const parsed = recordlySchema.safeParse(value);
	if (parsed.success) {
		return {
			data: parsed.data as RecordlyClipData,
			ok: issues.length === 0,
			issues,
		};
	}
	// Unreachable in practice after the per-section catches above; kept as
	// a last-resort guard so a future schema change can never zero-out
	// valid sections silently — issues carry both collectors' findings.
	const fallback = recordlySchema.parse({});
	return {
		data: fallback as RecordlyClipData,
		ok: false,
		issues: [
			...issues,
			...parsed.error.issues.map(
				(issue) => `${issue.path.join(".")}: ${issue.message}`,
			),
		],
	};
}

// Warn-once per distinct issue set: readRecordlyData runs on render paths,
// so identical corruption must not spam the console every frame.
const warnedIssueSets = new Set<string>();

/** Read the namespaced data from a clip's `details`. */
export function readRecordlyData(
	details: Record<string, unknown> | undefined,
): RecordlyClipData | null {
	const raw = details?.recordly;
	if (raw == null || typeof raw !== "object") return null;
	const result = parseRecordlyData(raw);
	if (result.issues.length > 0) {
		const key = result.issues.join("\n");
		if (!warnedIssueSets.has(key)) {
			warnedIssueSets.add(key);
			console.warn(
				`[recordly] invalid settings fields replaced with defaults: ${result.issues.join("; ")}`,
			);
		}
	}
	return result.data;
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
