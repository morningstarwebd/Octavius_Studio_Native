/**
 * Structural normalisation for screen-recording clip data.
 *
 * The schema in `schema.ts` guarantees types and ranges. This module enforces
 * the invariants the renderer relies on but a schema cannot express: ordered
 * spans, non-empty regions, unique ids and spans clamped to the clip duration.
 */

import { sortCaptionCues } from "./caption-ops";
import { parseRecordlyData } from "./schema";
import type {
	AnnotationRegion,
	AudioRegion,
	CaptionCue,
	ClipRegion,
	RecordlyClipData,
	SpeedRegion,
	ZoomRegion,
} from "./types";
import { normalizeWebcamCropRegion } from "./webcam";

const MIN_REGION_MS = 1;

function clampSpan(
	startMs: number,
	endMs: number,
	durationMs: number,
): { startMs: number; endMs: number } {
	const limit = Math.max(0, durationMs);
	const start = Math.max(
		0,
		Math.min(Math.round(startMs), Math.max(0, limit - MIN_REGION_MS)),
	);
	const end = Math.max(
		start + MIN_REGION_MS,
		Math.min(Math.round(endMs), limit),
	);
	return { startMs: start, endMs: Math.max(start + MIN_REGION_MS, end) };
}

/** Drop invalid spans, clamp to the clip and sort chronologically. */
export function normalizeZoomRegions(
	regions: ZoomRegion[],
	durationMs: number,
): ZoomRegion[] {
	return regions
		.filter(
			(region) =>
				region && typeof region.id === "string" && region.id.length > 0,
		)
		.map((region) => ({
			...region,
			...clampSpan(region.startMs, region.endMs, durationMs),
		}))
		.sort(
			(left, right) => left.startMs - right.startMs || left.endMs - right.endMs,
		);
}

export function normalizeAnnotations(
	annotations: AnnotationRegion[],
	durationMs: number,
): AnnotationRegion[] {
	return annotations
		.filter((annotation) => annotation && typeof annotation.id === "string")
		.map((annotation) => ({
			...annotation,
			...clampSpan(annotation.startMs, annotation.endMs, durationMs),
		}))
		.sort(
			(left, right) =>
				left.zIndex - right.zIndex ||
				left.startMs - right.startMs ||
				left.id.localeCompare(right.id),
		);
}

export function normalizeCaptionCues(
	cues: CaptionCue[],
	durationMs: number,
): CaptionCue[] {
	return sortCaptionCues(
		cues
			.filter((cue) => cue && typeof cue.id === "string")
			.map((cue) => ({
				...cue,
				...clampSpan(cue.startMs, cue.endMs, durationMs),
			})),
	);
}

export function normalizeAudioRegions(
	regions: AudioRegion[],
	durationMs: number,
): AudioRegion[] {
	return regions
		.filter((region) => region && typeof region.id === "string")
		.map((region) => ({
			...region,
			...clampSpan(region.startMs, region.endMs, durationMs),
		}))
		.sort((left, right) => left.startMs - right.startMs);
}

export function normalizeSpeedRegions(
	regions: SpeedRegion[],
	durationMs: number,
): SpeedRegion[] {
	return regions
		.filter((region) => region && typeof region.id === "string")
		.map((region) => ({
			...region,
			...clampSpan(region.startMs, region.endMs, durationMs),
		}))
		.sort((left, right) => left.startMs - right.startMs);
}

/**
 * Clip regions keep their authored order: timeline order is the sequence and
 * must not be re-derived from trim positions.
 */
export function normalizeClipRegions(
	regions: ClipRegion[],
	durationMs: number,
): ClipRegion[] {
	return regions
		.filter((region) => region && typeof region.id === "string")
		.map((region) => {
			const span = clampSpan(region.startMs, region.endMs, durationMs);
			const speed =
				Number.isFinite(region.speed) && region.speed > 0 ? region.speed : 1;
			return { ...region, ...span, speed };
		});
}

/** Apply every structural invariant to a parsed clip payload. */
export function normalizeRecordlyData(
	data: RecordlyClipData,
	durationMs: number,
): RecordlyClipData {
	const parsed = parseRecordlyData(data).data;
	const safeDuration = Math.max(0, durationMs);
	return {
		...parsed,
		camera: {
			...parsed.camera,
			regions: normalizeZoomRegions(parsed.camera.regions, safeDuration),
		},
		annotations: normalizeAnnotations(parsed.annotations, safeDuration),
		captions: {
			cues: normalizeCaptionCues(parsed.captions.cues, safeDuration),
			settings: parsed.captions.settings,
		},
		audioRegions: normalizeAudioRegions(parsed.audioRegions, safeDuration),
		speedRegions: normalizeSpeedRegions(parsed.speedRegions, safeDuration),
		clipRegions: normalizeClipRegions(parsed.clipRegions, safeDuration),
		webcam: {
			...parsed.webcam,
			cropRegion: normalizeWebcamCropRegion(parsed.webcam.cropRegion),
		},
		cursor: {
			...parsed.cursor,
			telemetry: [...parsed.cursor.telemetry].sort(
				(a, b) => a.timeMs - b.timeMs,
			),
		},
	};
}

/** Does the payload contain any enabled editing feature worth rendering? */
export function hasActiveRecordlyContent(data: RecordlyClipData): boolean {
	return (
		data.enabled &&
		(data.camera.regions.length > 0 ||
			(data.cursor.enabled && data.cursor.telemetry.length > 0) ||
			data.annotations.length > 0 ||
			data.captions.cues.length > 0 ||
			data.webcam.enabled ||
			data.audioRegions.length > 0 ||
			data.speedRegions.length > 0 ||
			data.clipRegions.length > 0)
	);
}
