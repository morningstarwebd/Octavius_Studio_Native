/**
 * locked-content.ts — TL-D4/B9: one central lock guard for the TS reducer.
 *
 * A locked track is the editor's promise that its contents do not move. The
 * reducer had per-case guards in a dozen places; this module resolves the
 * tracks a command can mutate so `reducer` can reject the WHOLE command before
 * any mutation, mirroring the Rust guard
 * (`rust/engine/crates/octavius-core/src/reducer/locks.rs`) scenario for
 * scenario. Both sides must agree: the facade mirrors commands to Rust even
 * when the TS leg declined.
 *
 * Deliberately NOT guarded (same policy as Rust): UPDATE_TRACK (the lock
 * toggle itself must stay available), selection/transport/view/marker/upload
 * commands, CLEAR_ALL, segment-cache bookkeeping and RIPPLE_DELETE (which
 * honours locks through its explicit scope).
 */
import type { EditorCommand } from "./commands";
import type { Project } from "./types";

interface Targets {
	clipIds: string[];
	trackIds: string[];
}

/** Clip/track ids named by the command itself, before link expansion. */
function directTargets(state: Project, command: EditorCommand): Targets {
	const clipIds: string[] = [];
	const trackIds: string[] = [];
	const payload = (command as { payload?: Record<string, unknown> }).payload ?? {};
	switch (command.type) {
		// ── Placement: the TARGET track gains content ──
		case "ADD_CLIP": {
			const clip = payload.clip as { trackId?: string } | undefined;
			if (typeof payload.trackId === "string") trackIds.push(payload.trackId);
			else if (clip?.trackId) trackIds.push(clip.trackId);
			break;
		}
		case "REMOVE_TRACK":
			if (typeof payload.trackId === "string") trackIds.push(payload.trackId);
			break;

		// ── Single-clip mutations ──
		case "MOVE_CLIP":
			if (typeof payload.clipId === "string") clipIds.push(payload.clipId);
			if (typeof payload.newTrackId === "string") trackIds.push(payload.newTrackId);
			break;
		case "APPLY_TRANSITION":
			for (const key of ["outgoingClipId", "incomingClipId"]) {
				if (typeof payload[key] === "string") clipIds.push(payload[key] as string);
			}
			break;
		case "REMOVE_TRANSITION":
		case "UPDATE_TRANSITION": {
			const transition = state.transitions?.[payload.transitionId as string] as
				| { outgoingClipId?: string; incomingClipId?: string | null }
				| undefined;
			if (transition?.outgoingClipId) clipIds.push(transition.outgoingClipId);
			if (transition?.incomingClipId) clipIds.push(transition.incomingClipId);
			break;
		}
		case "CLONE_CLIP_TO_NEW_LANE":
		case "SPLIT_CLIP":
		case "CLONE_CLIP":
		case "UNMERGE_CLIP":
		case "UPDATE_CLIP":
		case "TRIM_CLIP":
		case "TRIM_CLIP_EDGE":
		case "APPLY_EFFECT":
		case "REMOVE_EFFECT":
		case "UPDATE_EFFECT":
		case "TOGGLE_EFFECT":
		case "SET_CLIP_LABEL":
		case "SET_CLIP_ROTOSCOPE_FLAGS":
		case "SET_KEYFRAME_TRACK":
		case "REMOVE_KEYFRAME_TRACK":
		case "SET_KEYFRAME_TRACKS":
		case "REMOVE_KEYFRAME_TRACKS":
		case "CLEAR_KEYFRAMES_FOR_CLIP":
			if (typeof payload.clipId === "string") clipIds.push(payload.clipId);
			break;

		// ── Multi-clip mutations ──
		case "RESOLVE_OVERWRITE":
		case "DELETE_CLIP":
		case "LINK_CLIPS":
		case "UNLINK_CLIPS":
		case "MERGE_CLIPS":
			if (Array.isArray(payload.clipIds)) {
				for (const id of payload.clipIds) {
					if (typeof id === "string") clipIds.push(id);
				}
			}
			break;

		// Everything else carries no track content.
		default:
			break;
	}
	return { clipIds, trackIds };
}

/** The id of a locked track that `command` would mutate, if any. */
export function lockedContentTarget(state: Project, command: EditorCommand): string | null {
	const { clipIds, trackIds } = directTargets(state, command);
	// The reducer is also called with intentionally partial states in tests and
	// migration code; a guard must never be the thing that crashes first.
	const clips = state.clips ?? {};
	const tracks = state.tracks ?? {};

	// A delete/split/trim cascades across the link group; a companion on a
	// locked track is locked content even when the named clip is not.
	const expanded = [...clipIds];
	for (const id of clipIds) {
		const group = clips[id]?.linkGroupId;
		if (!group) continue;
		for (const [otherId, other] of Object.entries(clips)) {
			if (other.linkGroupId === group) expanded.push(otherId);
		}
	}

	for (const id of expanded) {
		const trackId = clips[id]?.trackId;
		if (trackId && tracks[trackId]?.locked === true) return trackId;
	}
	for (const trackId of trackIds) {
		if (tracks[trackId]?.locked === true) return trackId;
	}
	return null;
}
