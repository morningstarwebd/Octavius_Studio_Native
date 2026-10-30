/**
 * recordly/audio-bed-plan.ts — materialise audio beds as first-class clips.
 *
 * Audio regions are authored inside the recording's namespace, but Octavius
 * only mixes real audio clips. This planner reconciles the region list against
 * the clips already carrying `recordlyAudioRegionId` and emits the ordinary
 * commands (one track add, clip adds, property updates, deletes) so the caller
 * can dispatch them as a single undo entry.
 *
 * Pure: it reads a state snapshot and returns commands; it never dispatches.
 */

import {
	addClip,
	addTrack,
	deleteClip,
	updateClipProperties,
} from "../engine/commands";
import {
	type Clip,
	type EditorCommand,
	type Track,
	createTrack,
} from "../engine/engine-core";
import {
	AUDIO_REGION_DETAILS_KEY,
	reconcileAudioRegions,
} from "./audio-to-clip";
import type { AudioRegion } from "./types";

export interface AudioBedPlacement {
	commands: EditorCommand[];
	/** Lane the beds land on (existing or newly created). */
	trackId: string;
	added: number;
	updated: number;
	removed: number;
}

/** Clips that were materialised from an audio region. */
export function materialisedBedClips(clips: readonly Clip[]): Clip[] {
	return clips.filter(
		(clip) =>
			clip.type === "audio" &&
			typeof clip.details?.[AUDIO_REGION_DETAILS_KEY] === "string",
	);
}

function nextTrackName(tracks: readonly Track[]): string {
	let highest = 0;
	for (const track of tracks) {
		if (track.type !== "audio") continue;
		const match = /^A(\d+)$/.exec(track.name.trim());
		if (match) highest = Math.max(highest, Number(match[1]));
	}
	return `A${highest + 1}`;
}

function nextTrackOrder(tracks: readonly Track[]): number {
	let highest = -1;
	for (const track of tracks) {
		if (track.type === "audio") highest = Math.max(highest, track.order);
	}
	return highest + 1;
}

/** The lane beds should use: an existing bed lane, an audio lane, or a new one. */
function resolveTrack(
	clips: readonly Clip[],
	tracks: readonly Track[],
	pinnedTrackId: string | null | undefined,
): { track: Track; existing: boolean } {
	const bedClipIds = new Set(materialisedBedClips(clips).map((clip) => clip.trackId));
	const pinned = pinnedTrackId
		? tracks.find((track) => track.id === pinnedTrackId && track.type === "audio")
		: undefined;
	if (pinned) return { track: pinned, existing: true };

	const bedLane = tracks.find((track) => bedClipIds.has(track.id));
	if (bedLane) return { track: bedLane, existing: true };

	const audioLane = tracks.find((track) => track.type === "audio");
	if (audioLane) return { track: audioLane, existing: true };

	return {
		track: createTrack("audio", {
			name: nextTrackName(tracks),
			order: nextTrackOrder(tracks),
		}),
		existing: false,
	};
}

/**
 * Plan the commands that make the timeline match `regions`.
 *
 * Returns a placement with an empty `commands` array when everything already
 * matches, and `null` when there is nothing to materialise at all.
 */
export function planAudioBeds(params: {
	regions: readonly AudioRegion[];
	clips: readonly Clip[];
	tracks: readonly Track[];
	/** Force a specific audio lane instead of reusing the bed lane. */
	trackId?: string | null;
}): AudioBedPlacement | null {
	const existingClips = materialisedBedClips(params.clips);
	if (params.regions.length === 0 && existingClips.length === 0) return null;

	const { track, existing } = resolveTrack(
		params.clips,
		params.tracks,
		params.trackId,
	);
	const plan = reconcileAudioRegions(
		[...params.regions],
		existingClips,
		{ trackId: track.id },
	);

	const commands: EditorCommand[] = [];
	if (!existing && (plan.add.length > 0 || plan.update.length > 0)) {
		commands.push(addTrack(track));
	}
	for (const clip of plan.add) commands.push(addClip(clip, track.id));
	for (const clip of plan.update) {
		commands.push(
			updateClipProperties(clip.id, {
				display: clip.display,
				trim: clip.trim,
				details: clip.details,
			}),
		);
	}
	for (const clipId of plan.remove) commands.push(deleteClip(clipId));

	return {
		commands,
		trackId: track.id,
		added: plan.add.length,
		updated: plan.update.length,
		removed: plan.remove.length,
	};
}
