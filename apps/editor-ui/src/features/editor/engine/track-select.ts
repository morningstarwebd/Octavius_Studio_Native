/**
 * Premiere-style "Track Select Forward" selection semantics.
 *
 * Pure computation only: given an engine `Project` and where the user clicked,
 * returns the set of clip ids that should become the new selection. The caller
 * is responsible for dispatching the result via SET_SELECTION — selection is
 * UI state, never a timeline mutation, so it must not create an undo entry.
 *
 * Rules (confirmed with the product owner):
 *  - Boundary is the clicked clip's `display.from` (clip click) or the clicked
 *    timeline position (empty-area click). It is NEVER the playhead.
 *  - Clips at or after the boundary are selected, regardless of gaps.
 *  - Linked audio/video companions are included so a clip never travels alone.
 *  - Shift+click (or empty-area click) selects forward across ALL tracks.
 *  - Backward selection is intentionally out of scope.
 */

import type { Project } from "./engine-core";
import { getLinkedClipIds } from "./engine-core";
import { selectOrderedTracks, selectTrackClips } from "./selectors";

export interface TrackForwardOptions {
	/** Clip that was clicked. Its `display.from` becomes the boundary. */
	anchorClipId?: string;
	/** Timeline position (ms) used as the boundary for empty-area clicks. */
	originTimeMs: number;
	/** Shift+click / empty-area click: scan every track instead of one. */
	allTracks: boolean;
}

export function computeTrackForwardSelection(
	state: Project,
	opts: TrackForwardOptions,
): string[] {
	const { anchorClipId, originTimeMs, allTracks } = opts;

	const anchorClip = anchorClipId ? state.clips[anchorClipId] : undefined;

	// Boundary is compared in the same time domain as clip.display.from.
	const boundary = anchorClip ? anchorClip.display.from : originTimeMs;

	// Which tracks to scan.
	const anchorTrackIds: string[] = allTracks
		? selectOrderedTracks(state).map((t) => t.id)
		: anchorClip
			? [anchorClip.trackId]
			: [];

	if (anchorTrackIds.length === 0) return [];

	const result = new Set<string>();
	for (const trackId of anchorTrackIds) {
		for (const clip of selectTrackClips(trackId)(state)) {
			if (clip.display.from >= boundary) {
				result.add(clip.id);
				// Bring linked audio/video along with the selection. A linked clip can
				// already be selected through the normal forward scan (allTracks), so
				// the Set de-duplicates.
				for (const linkedId of getLinkedClipIds(state, clip.id)) {
					result.add(linkedId);
				}
			}
		}
	}

	return [...result];
}
