/**
 * engine/snap-time.ts
 *
 * One-shot drop-time snap for media drops — the same 20 px magnetic zone the
 * live drag uses, evaluated as a hard snap to the nearest boundary edge,
 * mark in/out or the playhead. Pure (no store reads), used by
 * `timeline-media-drop.ts` so dropping media respects the magnet toggle.
 */

import type { Project } from "./engine-core";
import { MAGNETIC_THRESHOLD_PX } from "./subsystems/snap-engine";

export function snapTimeMs(
	rawMs: number,
	pixelsPerMs: number,
	state: Project,
): number {
	const threshold = MAGNETIC_THRESHOLD_PX / Math.max(pixelsPerMs, 1e-9);
	let best = rawMs;
	let bestDist = threshold;
	for (const clip of Object.values(state.clips)) {
		const from = clip.display?.from;
		const to = clip.display?.to;
		if (typeof from === "number") {
			const d = Math.abs(from - rawMs);
			if (d < bestDist) {
				best = from;
				bestDist = d;
			}
		}
		if (typeof to === "number") {
			const d = Math.abs(to - rawMs);
			if (d < bestDist) {
				best = to;
				bestDist = d;
			}
		}
	}
	const ui = state.ui as {
		playheadTime?: number;
		markIn?: number | null;
		markOut?: number | null;
	};
	const candidates: Array<number | null | undefined> = [
		ui?.playheadTime,
		ui?.markIn,
		ui?.markOut,
	];
	for (const c of candidates) {
		if (typeof c === "number" && Number.isFinite(c)) {
			const d = Math.abs(c - rawMs);
			if (d < bestDist) {
				best = c;
				bestDist = d;
			}
		}
	}
	return best;
}
