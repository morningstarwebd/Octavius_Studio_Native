"use client";

/**
 * Caption cue → timeline carrier plumbing for the Captions panel.
 *
 * Mirrors the annotation carrier flow: the canonical cues stay in
 * `details.recordly.captions.cues`, and this hook plans the transparent carrier
 * clips that make a cue selectable and draggable on the timeline. Every plan is
 * dispatched as one undo entry.
 */

import { useCallback, useMemo } from "react";
import {
	addClip,
	addTrack,
	deleteClips,
	moveClip,
	updateClipProperties,
} from "../../engine/commands";
import { type EditorCommand, createTrack } from "../../engine/engine-core";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectAllClips, selectOrderedTracks } from "../../engine/selectors";
import {
	CAPTION_CARRIER_DETAILS_KEY,
	CAPTION_TRACK_NAME,
	type CaptionClipContext,
	captionToClip,
	reconcileCaptionCarriers,
} from "../caption-to-clip";
import type { CaptionCue } from "../types";
import type { RecordlyClipBridge } from "./use-recordly-clip";

export interface CaptionCarrierActions {
	/** Mirror the full cue list onto the "Captions" lane. */
	sync(cues: readonly CaptionCue[]): void;
	/** Commands that put one newly created cue on the timeline. */
	quickAdd(cue: CaptionCue): EditorCommand[];
}

/**
 * Carriers share one lane so overlapping cues stack instead of spawning a track
 * per cue. An existing video track named "Captions" is reused; otherwise one is
 * created above the other video tracks.
 */
export function useCaptionCarriers(
	bridge: RecordlyClipBridge,
): CaptionCarrierActions {
	const tracks = useEngineSelector(selectOrderedTracks);
	const clips = useEngineSelector(selectAllClips);

	const ensureTrack = useCallback((): {
		trackId: string;
		commands: EditorCommand[];
	} | null => {
		const owner = bridge.clip;
		if (!owner) return null;
		const videoTracks = tracks.filter((track) => track.group === "video");
		const existing = videoTracks.find(
			(track) => track.name === CAPTION_TRACK_NAME,
		);
		if (existing) return { trackId: existing.id, commands: [] };
		const order =
			videoTracks.reduce((max, track) => Math.max(max, track.order), -1) + 1;
		const track = createTrack("video", { name: CAPTION_TRACK_NAME, order });
		return { trackId: track.id, commands: [addTrack(track)] };
	}, [bridge.clip, tracks]);

	const carriers = useMemo(
		() =>
			clips.filter(
				(clip) =>
					typeof clip.details?.[CAPTION_CARRIER_DETAILS_KEY] === "string",
			),
		[clips],
	);

	const sync = useCallback(
		(cues: readonly CaptionCue[]) => {
			const owner = bridge.clip;
			const lane = ensureTrack();
			if (!owner || !lane) return;
			const ctx: CaptionClipContext = {
				trackId: lane.trackId,
				clipStartMs: owner.display.from,
			};
			const plan = reconcileCaptionCarriers(cues, carriers, ctx);
			const currentTrackIds = new Map(
				carriers.map((clip) => [clip.id, clip.trackId]),
			);
			const commands: EditorCommand[] = [
				...lane.commands,
				...plan.add.map((clip) => addClip(clip, clip.trackId)),
				...plan.update.flatMap((clip) => [
					...(currentTrackIds.get(clip.id) !== clip.trackId
						? [moveClip(clip.id, clip.display.from, clip.trackId)]
						: []),
					updateClipProperties(clip.id, {
						name: clip.name,
						display: clip.display,
						trim: clip.trim,
					}),
				]),
				...(plan.remove.length > 0 ? [deleteClips(plan.remove)] : []),
			];
			if (commands.length === 0) return;
			bridge.dispatchAll(commands, "screen recording.sync captions");
		},
		[bridge, carriers, ensureTrack],
	);

	const quickAdd = useCallback(
		(cue: CaptionCue): EditorCommand[] => {
			const owner = bridge.clip;
			const lane = ensureTrack();
			if (!owner || !lane) return [];
			const carrier = captionToClip(cue, {
				trackId: lane.trackId,
				clipStartMs: owner.display.from,
			});
			return [...lane.commands, addClip(carrier, carrier.trackId)];
		},
		[bridge.clip, ensureTrack],
	);

	return { sync, quickAdd };
}
