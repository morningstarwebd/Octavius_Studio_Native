/**
 * Compatibility fallback: TS click-to-zoom suggestions for imported files or
 * captures that did not carry native keyframes. A fresh native take does not
 * use this path — Rust generates the keyframes at stop.
 */

import { nanoid } from "../../engine/engine-core";
import type { NativeRecordingResult } from "../../bridge/native-recording-client";
import { buildInteractionZoomSuggestions } from "../auto-zoom";
import { SUGGESTED_REGION_LENGTH_MS, suggestedZoomRegions } from "../auto-zoom-apply";
import { shouldAutoApplyFreshRecordingZoomsForSource } from "../auto-zoom-detection";
import { readRecordingPreferences } from "../model/recording-preferences";
import type { CaptureMetadata, CursorTelemetryPoint, ZoomRegion } from "../types";

export interface FallbackZoomDeps {
	autoApplyZooms?: () => boolean;
	platform?: () => string | undefined;
}

function hostPlatform(): string | undefined {
	return typeof navigator === "undefined" ? undefined : navigator.platform;
}

export function freshRecordingZoomRegions(
	result: NativeRecordingResult,
	capture: CaptureMetadata,
	telemetry: readonly CursorTelemetryPoint[],
	deps: FallbackZoomDeps,
): ZoomRegion[] {
	const enabled = deps.autoApplyZooms
		? deps.autoApplyZooms()
		: readRecordingPreferences().autoApplyZooms;
	if (!enabled) return [];
	const platform = deps.platform ? deps.platform() : hostPlatform();
	if (
		!shouldAutoApplyFreshRecordingZoomsForSource(
			capture.captureWidth,
			capture.captureHeight,
			platform,
		)
	) {
		return [];
	}
	const suggestion = buildInteractionZoomSuggestions({
		cursorTelemetry: [...telemetry],
		totalMs: result.durationMs,
		defaultDurationMs: SUGGESTED_REGION_LENGTH_MS,
	});
	if (suggestion.status !== "ok") return [];
	return suggestedZoomRegions(
		suggestion.suggestions,
		result.durationMs,
		() => `zoom-${nanoid()}`,
	);
}
