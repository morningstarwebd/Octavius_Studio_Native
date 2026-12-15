/**
 * source-insert.ts
 *
 * Pure planner for Source Monitor Insert edits (Phase 3, plan §7.2).
 * Insert ripples: every existing clip at/after the edit point on
 * unlocked tracks shifts later by the inserted duration as ONE
 * transaction when the caller dispatches the returned commands in a
 * single batch. Locked-track policy (OCTAVIUS-DECISION, plan §7.2):
 * a locked *destination* track rejects the whole edit; non-targeted
 * locked tracks never shift and are enumerated in the result; a link
 * group shifts only when every member qualifies and unlocks.
 * BETWEEN transitions straddling the shift boundary are removed
 * (their interval would otherwise detach from one side).
 *
 * Rust mirror: `octavius_core::source_edit::insert_source_clips`.
 */

import type { Clip, EditorCommand, Project } from "../engine/engine-core";
import { addClip, removeTransition, updateClipProperties } from "../engine/commands";

const EPSILON_MS = 0.5;

export type InsertPlanResult =
	| {
			ok: true;
			commands: EditorCommand[];
			shiftedLockedTrackIds: string[];
			removedTransitionIds: string[];
	  }
	| { ok: false; error: string };

export function planInsertCommands(
	state: Project,
	placements: Clip[],
	atMs: number,
): InsertPlanResult {
	if (placements.length === 0) {
		return { ok: false, error: "NothingToPlace: no clips to insert" };
	}
	const durationMs = placements[0].display.to - placements[0].display.from;
	if (!(durationMs > EPSILON_MS)) {
		return { ok: false, error: "InvalidRange: inserted range has no duration" };
	}
	for (const p of placements) {
		const d = p.display.to - p.display.from;
		if (Math.abs(d - durationMs) > EPSILON_MS) {
			return { ok: false, error: "DurationMismatch: placements must share one duration" };
		}
		const track = state.tracks[p.trackId];
		if (!track) {
			return { ok: false, error: `TrackNotFound: ${p.trackId}` };
		}
		if (track.locked) {
			return {
				ok: false,
				error: `TrackLocked: destination track ${track.name ?? p.trackId} is locked`,
			};
		}
	}

	const allClips = Object.values(state.clips) as Clip[];
	const byGroup = new Map<string, Clip[]>();
	for (const c of allClips) {
		if (!c.linkGroupId) continue;
		const group = byGroup.get(c.linkGroupId) ?? [];
		group.push(c);
		byGroup.set(c.linkGroupId, group);
	}

	const shifted = new Set<string>();
	const shiftedLockedTrackIds: string[] = [];
	const noteLocked = (trackId: string) => {
		if (!shiftedLockedTrackIds.includes(trackId)) shiftedLockedTrackIds.push(trackId);
	};
	const decidedGroups = new Set<string>();
	for (const clip of allClips) {
		if (clip.display.from < atMs - EPSILON_MS) continue;
		if (clip.linkGroupId) {
			if (decidedGroups.has(clip.linkGroupId)) continue;
			decidedGroups.add(clip.linkGroupId);
			const group = byGroup.get(clip.linkGroupId) ?? [clip];
			const allQualify = group.every((m) => m.display.from >= atMs - EPSILON_MS);
			const anyLocked = group.some((m) => state.tracks[m.trackId]?.locked === true);
			if (allQualify && !anyLocked) {
				for (const m of group) shifted.add(m.id);
			} else {
				for (const m of group) {
					if (m.display.from >= atMs - EPSILON_MS) noteLocked(m.trackId);
				}
			}
			continue;
		}
		if (state.tracks[clip.trackId]?.locked === true) {
			noteLocked(clip.trackId);
			continue;
		}
		shifted.add(clip.id);
	}

	const commands: EditorCommand[] = [];
	for (const clip of allClips) {
		if (!shifted.has(clip.id)) continue;
		commands.push(
			updateClipProperties(clip.id, {
				display: {
					from: clip.display.from + durationMs,
					to: clip.display.to + durationMs,
				},
			}),
		);
	}

	const removedTransitionIds: string[] = [];
	for (const t of Object.values(state.transitions ?? {})) {
		if (t.placement !== "BETWEEN" || !t.incomingClipId) continue;
		const outShifted = shifted.has(t.outgoingClipId);
		const inShifted = shifted.has(t.incomingClipId);
		if (outShifted !== inShifted) {
			removedTransitionIds.push(t.id);
			commands.push(removeTransition(t.id));
		}
	}

	for (const p of placements) {
		commands.push(addClip(p, p.trackId));
	}

	return { ok: true, commands, shiftedLockedTrackIds, removedTransitionIds };
}
