/**
 * Zoom region resolution: strength envelope, dominance and connected zooms.
 *
 * Constants and sampling semantics are the documented behaviour contract.
 * The camera consumes the dominant region; it never reads Recordly state.
 *
 * Note: the source contract resolves the zoom in/out envelope with the
 * `recordly` ease-out curve regardless of the stored easing preference. The
 * preference is persisted and editable, but the sampled envelope is fixed.
 */

import { ZOOM_DEPTH_SCALES } from "./defaults";
import { clamp, clamp01, easeOutZoom } from "./easing";
import type { CameraSettings, ZoomDepth, ZoomFocus, ZoomRegion } from "./types";

export const CHAINED_ZOOM_PAN_GAP_MS = 1350;
export const CONNECTED_ZOOM_PAN_DURATION_MS = 1000;
export const ZOOM_IN_OVERLAP_MS = 1000;
export const ZOOM_ANIMATION_DELAY_MS = 500;
export const TRANSITION_WINDOW_MS = 1015.05;
export const ZOOM_IN_TRANSITION_WINDOW_MS = TRANSITION_WINDOW_MS * 1.5;
export const ZOOM_OUT_EARLY_START_MS = 500;

export function getZoomScale(region: Pick<ZoomRegion, "depth">): number {
	return ZOOM_DEPTH_SCALES[region.depth as ZoomDepth] ?? ZOOM_DEPTH_SCALES[1];
}

/** Shortest span a timeline drag may leave behind. */
export const MIN_ZOOM_REGION_MS = 120;

/**
 * Move or resize one region in clip-local time, as the timeline drag does.
 *
 * `targetMs` is the requested new edge (or new start for a move); the result is
 * clamped so the region stays inside the clip and never collapses below
 * `MIN_ZOOM_REGION_MS`. Pure, so the drag contract is testable without a DOM.
 */
export function retimeRegion(
	region: ZoomRegion,
	edge: "move" | "start" | "end",
	targetMs: number,
	durationMs: number,
): ZoomRegion {
	const limit = Math.max(0, durationMs);
	if (edge === "move") {
		const span = Math.max(MIN_ZOOM_REGION_MS, region.endMs - region.startMs);
		const startMs = clamp(Math.round(targetMs), 0, Math.max(0, limit - span));
		return { ...region, startMs, endMs: Math.min(limit, startMs + span) };
	}
	if (edge === "start") {
		const startMs = clamp(
			Math.round(targetMs),
			0,
			Math.max(0, region.endMs - MIN_ZOOM_REGION_MS),
		);
		return { ...region, startMs };
	}
	const endMs = clamp(
		Math.round(targetMs),
		Math.min(limit, region.startMs + MIN_ZOOM_REGION_MS),
		limit,
	);
	return { ...region, endMs };
}

export function computeRegionStrength(
	region: ZoomRegion,
	timeMs: number,
	options: { zoomInDurationMs?: number; zoomOutDurationMs?: number } = {},
): number {
	const zoomInDurationMs = Math.max(
		1,
		options.zoomInDurationMs ?? ZOOM_IN_TRANSITION_WINDOW_MS,
	);
	const zoomOutDurationMs = Math.max(
		1,
		options.zoomOutDurationMs ?? TRANSITION_WINDOW_MS,
	);
	const adjustedTimeMs = timeMs - ZOOM_ANIMATION_DELAY_MS;
	const leadInStart =
		region.startMs + ZOOM_IN_OVERLAP_MS - ZOOM_IN_TRANSITION_WINDOW_MS;
	let zoomOutStart = region.endMs - ZOOM_OUT_EARLY_START_MS;
	let zoomInEnd = leadInStart + zoomInDurationMs;

	if (zoomInEnd > zoomOutStart) {
		const midpoint = (zoomInEnd + zoomOutStart) / 2;
		zoomInEnd = midpoint;
		zoomOutStart = midpoint;
	}

	const leadOutEnd = zoomOutStart + zoomOutDurationMs;
	if (adjustedTimeMs < leadInStart || adjustedTimeMs > leadOutEnd) return 0;
	if (adjustedTimeMs < zoomInEnd) {
		return easeOutZoom((adjustedTimeMs - leadInStart) / zoomInDurationMs);
	}
	if (adjustedTimeMs <= zoomOutStart) return 1;
	return (
		1 -
		easeOutZoom(clamp01((adjustedTimeMs - zoomOutStart) / zoomOutDurationMs))
	);
}

export function getFocusBoundsForScale(zoomScale: number): {
	minX: number;
	maxX: number;
	minY: number;
	maxY: number;
} {
	const margin = 1 / (2 * Math.max(1, zoomScale));
	return { minX: margin, maxX: 1 - margin, minY: margin, maxY: 1 - margin };
}

export function clampFocusToScale(
	focus: ZoomFocus,
	zoomScale: number,
): ZoomFocus {
	const bounds = getFocusBoundsForScale(zoomScale);
	return {
		cx: clamp(focus.cx, bounds.minX, bounds.maxX),
		cy: clamp(focus.cy, bounds.minY, bounds.maxY),
	};
}

interface ConnectedPair {
	currentRegion: ZoomRegion;
	nextRegion: ZoomRegion;
	transitionStart: number;
	transitionEnd: number;
}

function getConnectedRegionPairs(
	regions: readonly ZoomRegion[],
): ConnectedPair[] {
	const sorted = [...regions].sort((a, b) => a.startMs - b.startMs);
	const pairs: ConnectedPair[] = [];
	for (let index = 0; index < sorted.length - 1; index += 1) {
		const currentRegion = sorted[index];
		const nextRegion = sorted[index + 1];
		if (nextRegion.startMs - currentRegion.endMs > CHAINED_ZOOM_PAN_GAP_MS)
			continue;
		pairs.push({
			currentRegion,
			nextRegion,
			transitionStart: currentRegion.endMs + ZOOM_ANIMATION_DELAY_MS,
			transitionEnd:
				currentRegion.endMs +
				ZOOM_ANIMATION_DELAY_MS +
				CONNECTED_ZOOM_PAN_DURATION_MS,
		});
	}
	return pairs;
}

export interface DominantRegion {
	region: ZoomRegion | null;
	strength: number;
	/** Always null in the source contract; kept for API stability. */
	blendedScale: number | null;
	/** Always null in the source contract; kept for API stability. */
	transition: null;
}

const EMPTY: DominantRegion = {
	region: null,
	strength: 0,
	blendedScale: null,
	transition: null,
};

function resolveFocus(region: ZoomRegion, scale: number): ZoomFocus {
	return clampFocusToScale(region.focus, scale);
}

function getActiveRegion(
	regions: readonly ZoomRegion[],
	timeMs: number,
	pairs: readonly ConnectedPair[],
	options: { zoomInDurationMs?: number; zoomOutDurationMs?: number },
): DominantRegion {
	const active = regions
		.map((region) => {
			const outgoing = pairs.find(
				(pair) => pair.currentRegion.id === region.id,
			);
			if (outgoing) {
				if (timeMs >= outgoing.transitionStart) return { region, strength: 0 };
				const zoomOutStart =
					outgoing.currentRegion.endMs -
					ZOOM_OUT_EARLY_START_MS +
					ZOOM_ANIMATION_DELAY_MS;
				if (timeMs >= zoomOutStart) return { region, strength: 1 };
			}

			const incoming = pairs.find((pair) => pair.nextRegion.id === region.id);
			if (incoming) {
				if (timeMs < incoming.transitionStart) return { region, strength: 0 };
				const nextZoomOutStart =
					incoming.nextRegion.endMs -
					ZOOM_OUT_EARLY_START_MS +
					ZOOM_ANIMATION_DELAY_MS;
				if (timeMs < nextZoomOutStart) return { region, strength: 1 };
			}

			return {
				region,
				strength: computeRegionStrength(region, timeMs, options),
			};
		})
		.filter((entry) => entry.strength > 0)
		.sort((left, right) => {
			if (right.strength !== left.strength)
				return right.strength - left.strength;
			return right.region.startMs - left.region.startMs;
		});

	if (active.length === 0) return EMPTY;
	const winner = active[0];
	const scale = getZoomScale(winner.region);
	return {
		region: { ...winner.region, focus: resolveFocus(winner.region, scale) },
		strength: winner.strength,
		blendedScale: null,
		transition: null,
	};
}

function getConnectedRegionHold(
	timeMs: number,
	pairs: readonly ConnectedPair[],
): DominantRegion | null {
	for (const pair of pairs) {
		if (timeMs >= pair.transitionEnd && timeMs < pair.nextRegion.startMs) {
			const scale = getZoomScale(pair.nextRegion);
			return {
				region: {
					...pair.nextRegion,
					focus: resolveFocus(pair.nextRegion, scale),
				},
				strength: 1,
				blendedScale: null,
				transition: null,
			};
		}
	}
	return null;
}

export function findDominantRegion(
	regions: readonly ZoomRegion[],
	timeMs: number,
	camera: Pick<
		CameraSettings,
		"connectZooms" | "zoomInDurationMs" | "zoomOutDurationMs"
	>,
): DominantRegion {
	const pairs = camera.connectZooms ? getConnectedRegionPairs(regions) : [];
	if (camera.connectZooms) {
		const hold = getConnectedRegionHold(timeMs, pairs);
		if (hold) return hold;
	}
	return getActiveRegion(regions, timeMs, pairs, {
		zoomInDurationMs: camera.zoomInDurationMs,
		zoomOutDurationMs: camera.zoomOutDurationMs,
	});
}
