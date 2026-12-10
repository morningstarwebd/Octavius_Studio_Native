/**
 * track-headers/segment-resize.ts
 *
 * Segment-height math for the track-header resize handle (D7).
 *
 * The drag handle reports the CUMULATIVE delta from pointer-down, so the
 * height it started from is the only correct base. Applying the cumulative
 * delta to the already-updated height compounds it on every rAF flush and
 * slams into the clamp almost instantly - the old defect.
 */

export function resizeSegmentHeight(
	baseHeight: number,
	cumulativeDelta: number,
	min: number,
	max: number,
): number {
	return Math.max(min, Math.min(max, baseHeight + cumulativeDelta));
}

/**
 * Applies one cumulative resize step to `group`. `base` is the height map
 * captured at drag start; `current` is the live map (kept for groups that
 * were never captured and for the fallback).
 */
export function applySegmentResize(
	current: Record<string, number>,
	base: Record<string, number>,
	group: string,
	cumulativeDelta: number,
	min: number,
	max: number,
	fallback: number,
): Record<string, number> {
	const start = base[group] ?? current[group] ?? fallback;
	return {
		...current,
		[group]: resizeSegmentHeight(start, cumulativeDelta, min, max),
	};
}
