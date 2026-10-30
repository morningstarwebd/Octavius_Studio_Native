/**
 * Cursor-follow focus state for the camera, split out of `camera.ts`.
 *
 * The state machine mirrors the source exporter's per-frame cursor-follow so
 * the deterministic camera track advances identically in preview and export.
 */

import { interpolateCursorPosition } from "./cursor";
import type { CursorTelemetryPoint, ZoomFocus } from "./types";
import { clampFocusToScale } from "./zoom-regions";

const SNAP_TO_EDGES_RATIO = 0.25;

export interface CursorFollowState {
	initialized: boolean;
	lastTimeMs: number;
	focusX: number;
	focusY: number;
	wasZoomed: boolean;
	reachedFullZoom: boolean;
	frozenFocusX: number;
	frozenFocusY: number;
}

export function createCursorFollowState(): CursorFollowState {
	return {
		initialized: false,
		lastTimeMs: 0,
		focusX: 0.5,
		focusY: 0.5,
		wasZoomed: false,
		reachedFullZoom: false,
		frozenFocusX: 0.5,
		frozenFocusY: 0.5,
	};
}

function clampSafeZoneRatio(ratio: number): number {
	if (!Number.isFinite(ratio)) return SNAP_TO_EDGES_RATIO;
	return Math.max(0, Math.min(0.49, ratio));
}

/** Safe-zone recentring, matching the documented cursor-follow behaviour. */
export function recenterFocusWhenCursorLeavesSafeZone(
	currentFocus: ZoomFocus,
	cursorFocus: ZoomFocus,
	zoomScale: number,
	safeZoneRatio = SNAP_TO_EDGES_RATIO,
): ZoomFocus {
	const halfSpan = 1 / (2 * Math.max(1, zoomScale));
	const visibleSpan = halfSpan * 2;
	const inset = visibleSpan * clampSafeZoneRatio(safeZoneRatio);

	const safeLeft = currentFocus.cx - halfSpan + inset;
	const safeRight = currentFocus.cx + halfSpan - inset;
	const safeTop = currentFocus.cy - halfSpan + inset;
	const safeBottom = currentFocus.cy + halfSpan - inset;

	const nextX =
		cursorFocus.cx < safeLeft || cursorFocus.cx > safeRight
			? cursorFocus.cx
			: currentFocus.cx;
	const nextY =
		cursorFocus.cy < safeTop || cursorFocus.cy > safeBottom
			? cursorFocus.cy
			: currentFocus.cy;

	return clampFocusToScale({ cx: nextX, cy: nextY }, zoomScale);
}

/**
 * Advance the cursor-follow camera one frame. Mirrors the source contract,
 * including freeze-on-zoom-out and re-seed on backwards time.
 */
export function stepCursorFollowFocus(
	state: CursorFollowState,
	cursorSamples: readonly CursorTelemetryPoint[],
	timeMs: number,
	zoomScale: number,
	zoomStrength: number,
	regionFocus: ZoomFocus,
	loop = false,
): ZoomFocus {
	const clampedRegionFocus = clampFocusToScale(regionFocus, zoomScale);

	if (zoomStrength < 0.01) {
		if (state.wasZoomed) {
			state.wasZoomed = false;
			state.initialized = false;
			state.reachedFullZoom = false;
		}
		return clampedRegionFocus;
	}

	const cursor = interpolateCursorPosition(cursorSamples, timeMs, loop);
	if (!cursor) {
		return state.initialized
			? { cx: state.focusX, cy: state.focusY }
			: clampedRegionFocus;
	}

	if (zoomStrength >= 0.99) state.reachedFullZoom = true;
	if (state.reachedFullZoom && zoomStrength < 0.99) {
		return { cx: state.frozenFocusX, cy: state.frozenFocusY };
	}

	const timeWentBackwards =
		state.initialized && timeMs + 0.5 < state.lastTimeMs;
	if (!state.initialized || !state.wasZoomed || timeWentBackwards) {
		state.lastTimeMs = timeMs;
		state.initialized = true;
		state.wasZoomed = true;
		state.focusX = clampedRegionFocus.cx;
		state.focusY = clampedRegionFocus.cy;
		state.frozenFocusX = clampedRegionFocus.cx;
		state.frozenFocusY = clampedRegionFocus.cy;
		return clampedRegionFocus;
	}

	state.lastTimeMs = timeMs;
	const target = recenterFocusWhenCursorLeavesSafeZone(
		{ cx: state.focusX, cy: state.focusY },
		cursor,
		zoomScale,
	);
	state.focusX = target.cx;
	state.focusY = target.cy;
	state.frozenFocusX = target.cx;
	state.frozenFocusY = target.cy;
	return target;
}
