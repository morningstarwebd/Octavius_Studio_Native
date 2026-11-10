/**
 * engine/track-forward-selection.ts
 *
 * Track Select Forward — single authority in the native shell, TS fallback
 * off-shell.
 *
 * The Rust port (`octavius-app` `timeline_ops::track_forward_selection`)
 * answers from the authoritative store; this module prefers it in the shell
 * and falls back to the local projection elsewhere (dev builds) — same
 * algorithm, same id set, one dispatch.
 *
 * Selection is UI state, never an undo entry.
 */

import { isNativeShell } from "../bridge/native-event-bridge";
import { invokeNative } from "../bridge/native-invoke";
import { computeTrackForwardSelection } from "./track-select";
import type { Project } from "./engine-core";

export interface TrackForwardArgs {
	anchorClipId?: string;
	originTimeMs?: number;
	allTracks?: boolean;
}

export async function trackForwardSelection(
	state: Project,
	args: TrackForwardArgs,
): Promise<string[]> {
	if (isNativeShell()) {
		try {
			const ids = await invokeNative<string[]>("octavius_track_forward_selection", {
				anchorClipId: args.anchorClipId,
				originMs: args.originTimeMs ?? 0,
				allTracks: args.allTracks ?? false,
			});
			if (ids) return ids;
		} catch (error) {
			console.error("[timeline] track-forward selection failed on native; falling back to TS", error);
		}
	}
	return computeTrackForwardSelection(state, {
		anchorClipId: args.anchorClipId,
		originTimeMs: args.originTimeMs ?? 0,
		allTracks: args.allTracks ?? false,
	});
}
