/**
 * source-monitor-edit.ts
 *
 * Pure planners for donor-style Source Monitor edits.
 *
 * The Source panel never writes a clip directly from React. It dispatches
 * typed EditorCommands, the same path the timeline drag gesture uses, so the
 * TS reducer and the Rust reducer apply an identical edit. These planners only
 * decide WHICH commands are needed; they never mutate state.
 */

import type { Clip, EditorCommand, Project } from "../engine/engine-core";
import { moveClip, splitClip } from "../engine/commands";

const EPSILON_MS = 0.5;

type ClipBag = Record<string, Clip>;

function usableClips(clips: ClipBag): Clip[] {
	return Object.values(clips).filter(
		(clip) =>
			!!clip &&
			Number.isFinite(clip.display?.from) &&
			Number.isFinite(clip.display?.to) &&
			clip.display.to > clip.display.from,
	);
}

/**
 * Insert (ripple): clips straddling the edit point must be split first so the
 * tail can move with the ripple and the head keeps its original source range.
 * A split is an explicit typed command; never guess a trim here.
 */
export function planRippleSplits(
	clips: ClipBag,
	insertedIds: Iterable<string>,
	startMs: number,
	isTrackLocked?: (trackId: string) => boolean,
): EditorCommand[] {
	if (!Number.isFinite(startMs)) return [];
	const inserted = new Set(insertedIds);
	return usableClips(clips)
		.filter(
			(clip) =>
				!inserted.has(clip.id) &&
				!(isTrackLocked?.(clip.trackId) ?? false) &&
				clip.display.from < startMs - EPSILON_MS &&
				clip.display.to > startMs + EPSILON_MS,
		)
		.sort((a, b) => a.display.from - b.display.from || a.id.localeCompare(b.id))
		.map((clip) => splitClip(clip.id, startMs));
}

/**
 * Shift every non-inserted clip at or after the edit point by the inserted
 * duration. Run AFTER `planRippleSplits` has been applied and the fresh state
 * re-read, so a newly split tail is included.
 */
export function planRippleShift(
	clips: ClipBag,
	insertedIds: Iterable<string>,
	startMs: number,
	shiftMs: number,
	isTrackLocked?: (trackId: string) => boolean,
): EditorCommand[] {
	if (!Number.isFinite(startMs) || !Number.isFinite(shiftMs) || shiftMs <= 0) return [];
	const inserted = new Set(insertedIds);
	return usableClips(clips)
		.filter(
			(clip) =>
				!inserted.has(clip.id) &&
				!(isTrackLocked?.(clip.trackId) ?? false) &&
				clip.display.from >= startMs - EPSILON_MS,
		)
		.sort((a, b) => a.display.from - b.display.from || a.id.localeCompare(b.id))
		.map((clip) => moveClip(clip.id, clip.display.from + shiftMs, clip.trackId));
}

/** Source range resolution shared by Insert and Overwrite. */
export function sourceRangeMs(
	totalDurationMs: number,
	inFrame: number | null,
	outFrame: number | null,
	fps: number,
): { sourceInMs: number; sourceOutMs: number; durationMs: number } | { error: string } {
	const safeFps = Number.isFinite(fps) && fps > 0 ? fps : 30;
	const safeTotal = Number.isFinite(totalDurationMs) && totalDurationMs > 0 ? totalDurationMs : 0;
	const inMs = inFrame === null ? 0 : (inFrame / safeFps) * 1000;
	// Inclusive out frame, matching selectedDurationFrames() and the scrubber
	// band: marking frame N selects frame N, not "up to but excluding N".
	const rawOutMs = outFrame === null ? safeTotal : ((outFrame + 1) / safeFps) * 1000;
	// The inclusive end of the last frame can exceed the container duration by
	// up to one frame (the same rounding that makes `out + 1` inclusive).
	const oneFrameMs = 1000 / safeFps;
	if (inMs < 0 || rawOutMs <= inMs || rawOutMs > safeTotal + EPSILON_MS + oneFrameMs) {
		return { error: "Source Out must be at or after Source In." };
	}
	const outMs = Math.min(safeTotal, rawOutMs);
	return {
		sourceInMs: inMs,
		sourceOutMs: outMs,
		durationMs: outMs - inMs,
	};
}

/** Current sequence playhead, read-only. Off-sequence edits are rejected. */
export function sequencePlayheadMs(project: Pick<Project, "ui">): number | null {
	const time = project.ui?.playheadTime;
	return Number.isFinite(time) && time !== undefined && time >= 0 ? time : null;
}
