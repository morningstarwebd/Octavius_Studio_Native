/**
 * Crop drag maths for the recording's crop editor.
 *
 * The dialog reports pointer movement as a fraction of the source box; this
 * module turns that into a stored `cropRegion` with the same clamps
 * `normalizeCropRegion` applies, so a drag can never leave the source or
 * collapse the region to a sliver.
 */

import { normalizeCropRegion } from "./layout";
import type { CropRegion } from "./types";

export type CropDragMode = "move" | "nw" | "ne" | "sw" | "se";

/** Smallest span a drag may leave behind, as a fraction of the source. */
export const MIN_CROP_SPAN = 0.02;

function clamp(value: number, min: number, max: number): number {
	return Math.min(max, Math.max(min, value));
}

export function applyCropDrag(
	origin: CropRegion,
	mode: CropDragMode,
	dx: number,
	dy: number,
): CropRegion {
	const deltaX = Number.isFinite(dx) ? dx : 0;
	const deltaY = Number.isFinite(dy) ? dy : 0;
	const base = normalizeCropRegion(origin);

	if (mode === "move") {
		return normalizeCropRegion({
			...base,
			x: clamp(base.x + deltaX, 0, Math.max(0, 1 - base.width)),
			y: clamp(base.y + deltaY, 0, Math.max(0, 1 - base.height)),
		});
	}

	const west = mode.includes("w");
	const east = mode.includes("e");
	const north = mode.includes("n");
	const south = mode.includes("s");

	let left = base.x;
	let right = base.x + base.width;
	let top = base.y;
	let bottom = base.y + base.height;

	if (west) left = clamp(base.x + deltaX, 0, right - MIN_CROP_SPAN);
	if (east) right = clamp(right + deltaX, left + MIN_CROP_SPAN, 1);
	if (north) top = clamp(base.y + deltaY, 0, bottom - MIN_CROP_SPAN);
	if (south) bottom = clamp(bottom + deltaY, top + MIN_CROP_SPAN, 1);

	return normalizeCropRegion({
		x: left,
		y: top,
		width: right - left,
		height: bottom - top,
	});
}
