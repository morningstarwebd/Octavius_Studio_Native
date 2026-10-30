/**
 * Turning auto-zoom suggestions into ready-to-commit zoom regions.
 *
 * Both entry points — the "Suggest from clicks" button and the pass that runs
 * when a fresh recording is ingested — go through here, so a suggestion is
 * fitted to the clip and to its depth's focus bounds identically however it
 * was produced.
 */

import type { SuggestedZoomRegion } from "./auto-zoom";
import type { ZoomDepth, ZoomRegion } from "./types";
import { clampFocusToScale, getZoomScale } from "./zoom-regions";

export const SUGGESTED_ZOOM_DEPTH: ZoomDepth = 3;

/**
 * The window a suggestion occupies when the algorithm needs a length. The
 * actual window comes from the click cluster plus padding; this is only the
 * fallback the suggestion builder accepts for API symmetry.
 */
export const SUGGESTED_REGION_LENGTH_MS = 1200;

/** A region must stay inside the clip and inside the focus bounds for its depth. */
export function fitZoomRegion(region: ZoomRegion, durationMs: number): ZoomRegion {
	const horizon = durationMs > 0 ? durationMs : Number.POSITIVE_INFINITY;
	const startMs = Math.max(0, Math.min(region.startMs, horizon - 1));
	const endMs = Math.max(startMs + 1, Math.min(region.endMs, horizon));
	return {
		...region,
		startMs,
		endMs,
		focus: clampFocusToScale(region.focus, getZoomScale({ depth: region.depth })),
	};
}

/** Suggested windows → automatic regions, one id per region. */
export function suggestedZoomRegions(
	suggestions: readonly SuggestedZoomRegion[],
	durationMs: number,
	createId: () => string,
): ZoomRegion[] {
	return suggestions.map((suggestion) =>
		fitZoomRegion(
			{
				id: createId(),
				startMs: suggestion.start,
				endMs: suggestion.end,
				depth: SUGGESTED_ZOOM_DEPTH,
				focus: suggestion.focus,
				mode: "auto",
			},
			durationMs,
		),
	);
}
