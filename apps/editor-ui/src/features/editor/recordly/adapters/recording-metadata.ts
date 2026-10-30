/**
 * recordly/adapters/recording-metadata.ts
 *
 * Native capture payload → schema-safe clip metadata.
 *
 * Every conversion here treats the native payload as untrusted input: a
 * non-finite number, an unknown enum string or a reversed pause span is
 * dropped rather than repaired, because a guessed clock map or telemetry point
 * is worse than a missing one.
 */

import type {
	NativeCursorSample,
	NativePauseInterval,
	NativeRecordingResult,
} from "../../bridge/native-recording-client";
import type { NativeImportResult } from "../../bridge/native-media-client";
import type {
	CaptureMetadata,
	CaptureSourceKind,
	CursorInteractionType,
	CursorTelemetryPoint,
	PauseInterval,
} from "../types";

const CAPTURE_KINDS: readonly CaptureSourceKind[] = [
	"display",
	"window",
	"area",
	"imported",
];

/** Mirrors the native clock's cap, so a corrupt file cannot bloat the clip. */
const MAX_PAUSE_INTERVALS = 10_000;

const INTERACTIONS: readonly CursorInteractionType[] = [
	"move",
	"click",
	"double-click",
	"right-click",
	"middle-click",
	"mouseup",
];

/** Capture kind from the native source kind, falling back to "imported". */
export function captureSourceKind(kind: string): CaptureSourceKind {
	return CAPTURE_KINDS.includes(kind as CaptureSourceKind)
		? (kind as CaptureSourceKind)
		: "imported";
}

/**
 * Cursor samples → schema telemetry. Non-finite samples are dropped (a bad
 * number must not poison the whole array through schema repair), and unknown
 * interaction strings fall back to a plain move rather than being invented.
 */
export function toCursorTelemetry(
	samples: readonly NativeCursorSample[],
): CursorTelemetryPoint[] {
	const points: CursorTelemetryPoint[] = [];
	for (const sample of samples) {
		if (
			!Number.isFinite(sample.timeMs) ||
			!Number.isFinite(sample.cx) ||
			!Number.isFinite(sample.cy)
		) {
			continue;
		}
		const point: CursorTelemetryPoint = {
			timeMs: Math.max(0, sample.timeMs),
			cx: Math.min(Math.max(sample.cx, 0), 1),
			cy: Math.min(Math.max(sample.cy, 0), 1),
		};
		if (sample.interaction) {
			point.interactionType = INTERACTIONS.includes(
				sample.interaction as CursorInteractionType,
			)
				? (sample.interaction as CursorInteractionType)
				: "move";
		}
		points.push(point);
	}
	return points;
}

/**
 * Paused spans → schema intervals. Malformed or reversed spans are dropped
 * rather than repaired: a guessed clock map is worse than none, and the media
 * itself already excludes the paused time.
 */
export function toPauseIntervals(
	intervals: readonly NativePauseInterval[] | undefined,
): PauseInterval[] {
	if (!Array.isArray(intervals)) return [];
	const spans: PauseInterval[] = [];
	for (const span of intervals) {
		if (
			!Number.isFinite(span.startMs) ||
			!Number.isFinite(span.endMs) ||
			span.endMs < span.startMs
		) {
			continue;
		}
		spans.push({
			startMs: Math.max(0, span.startMs),
			endMs: Math.max(0, span.endMs),
		});
		if (spans.length >= MAX_PAUSE_INTERVALS) break;
	}
	return spans;
}

/** Capture provenance for the clip; probe values win when they disagree. */
export function captureMetadataFrom(
	result: NativeRecordingResult,
	imported: NativeImportResult,
): CaptureMetadata {
	const pauseIntervals = toPauseIntervals(result.pauseIntervals);
	return {
		sourceKind: captureSourceKind(result.sourceKind),
		captureWidth: imported.width ?? result.width,
		captureHeight: imported.height ?? result.height,
		captureFps: imported.fps ?? result.fps,
		coordinateSpace: "captured-frame-normalized",
		captureClockOriginMs: 0,
		...(pauseIntervals.length > 0 ? { pauseIntervals } : {}),
	};
}
