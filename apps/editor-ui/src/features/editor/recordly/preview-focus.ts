/**
 * Preview focus mapping for the screen-recording zoom.
 *
 * The preview overlay reports where the pointer landed inside the visible
 * footage rect (0..1 on each axis). This module owns the conversion into the
 * domain's focus contract, including the per-depth clamp, so the DOM component
 * stays a thin wire and the numbers are testable without a React tree.
 */

import type { ZoomDepth, ZoomFocus } from "./types";
import { clampFocusToScale, getZoomScale } from "./zoom-regions";

/** Missing or hostile pointer maths must never move the focus off-centre. */
function unit(value: number): number {
	if (!Number.isFinite(value)) return 0.5;
	return Math.min(1, Math.max(0, value));
}

/**
 * Frame-normalised pointer position → stored region focus for one depth.
 *
 * The clamp is the same `clampFocusToScale` the panel and auto-apply use, so a
 * focus dragged to an edge can never ask the camera for pixels that do not
 * exist at that zoom level.
 */
export function focusFromPreviewPoint(
	point: { x: number; y: number },
	depth: ZoomDepth,
): ZoomFocus {
	return clampFocusToScale(
		{ cx: unit(point.x), cy: unit(point.y) },
		getZoomScale({ depth }),
	);
}
