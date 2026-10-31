/**
 * Mask Path tracking actions (MaskEditor track buttons).
 *
 * The tracker itself is the vendored donor pipeline in the shell
 * (`octavius_track_mask`); this module only:
 *   1. decides the clip-local frame range for the requested direction,
 *   2. invokes the native client (progress reported back per frame batch),
 *   3. writes the six affine channels into the EXISTING keyframe engine
 *      (`mask.{maskId}.{a|b|c|d|tx|ty}`) as one undoable batch.
 *
 * No parallel animation system: preview samples these tracks
 * (`player/mask-tracking.ts`), export/native evaluation samples the same
 * tracks (`clip_eval::masks`).
 *
 * DIRECTIONS
 * ----------
 * Forward tracks from the playhead to the clip end; backward tracks from the
 * playhead to the clip start. The native seed is always the playhead frame, so
 * backward keyframes carry NEGATIVE clip-local offsets — the stored affine is
 * still seed→frame, which is exactly what the evaluator samples.
 */

import { dispatchEditorCommand } from "../../bridge/dispatch-facade";
import { setPlayhead, setKeyframeTracks, removeKeyframeTracks } from "../../engine/commands";
import { engineStore, nanoid } from "../../engine/engine-core";
import type { Keyframe, KeyframeTrack } from "../../engine/keyframe-engine";
import {
	nativeMaskTrackingClient,
	type MaskTrackingMethod,
	type NativeMaskKeyframe,
} from "../../bridge/native-mask-tracking-client";
import { getClipLocalTimeMs } from "../../engine/clip-time";
import { getKeyframesDirect } from "../../store/use-keyframe-store";
import {
	MASK_TRACK_DEFAULTS,
	MASK_TRACK_SUFFIXES,
	maskTrackProperty,
} from "../../player/mask-tracking";

/** One press tracks at most this much of the clip (decode cost bound). */
const MAX_TRACK_WINDOW_MS = 60_000;
/** Hard cap on decoded frames per direction, independent of the project fps. */
const MAX_TRACK_FRAMES = 1_800;

export type MaskTrackDirection = "forward" | "backward" | "both";

export interface MaskTrackProgress {
	/** Frames completed in the current direction run. */
	done: number;
	/** Frames planned for the current direction run. */
	total: number;
	direction: MaskTrackDirection;
}

interface ClipTiming {
	displayFrom: number;
	durationMs: number;
	fps: number;
	trimFromMs: number;
	sourceRate: number;
}

interface EngineClipLike {
	display?: { from?: number; to?: number };
	trim?: { from?: number };
	details?: Record<string, unknown>;
}

function readClipTiming(clipId: string): ClipTiming | null {
	const state = engineStore.getState() as {
		clips?: Record<string, EngineClipLike>;
		sequences?: Record<string, { fps?: number }>;
		rootSequenceId?: string;
	};
	const clip = state.clips?.[clipId];
	if (!clip) return null;
	const displayFrom = Number(clip.display?.from ?? 0);
	const displayTo = Number(clip.display?.to ?? displayFrom);
	const fpsRaw = state.sequences?.[state.rootSequenceId ?? ""]?.fps ?? 30;
	const fps = Number.isFinite(fpsRaw) && fpsRaw > 0 ? fpsRaw : 30;
	const details = clip.details ?? {};
	const playbackRate = Number(details.playbackRate ?? 1) || 1;
	const timeRemap = Number(details.timeRemap ?? 0);
	const sourceRate = Math.max(
		0.0625,
		(timeRemap > 0 ? timeRemap / 100 : 1) * playbackRate,
	);
	return {
		displayFrom,
		durationMs: Math.max(0, displayTo - displayFrom),
		fps,
		trimFromMs: Number(clip.trim?.from ?? 0),
		sourceRate,
	};
}

export interface MaskTrackRunOutcome {
	/** Number of frames that produced a keyframe (seed included). */
	frames: number;
	lastTrackedFrame: number;
	lostReason: string | null;
	/** Mean inlier count reported by the native tracker (0..1), or null. */
	confidence: number | null;
	/** True when the shell is not present (web-only session). */
	unavailable: boolean;
	error: string | null;
	direction: MaskTrackDirection;
}

function emptyOutcome(
	direction: MaskTrackDirection,
	patch: Partial<MaskTrackRunOutcome> = {},
): MaskTrackRunOutcome {
	return {
		frames: 0,
		lastTrackedFrame: -1,
		lostReason: null,
		confidence: null,
		unavailable: false,
		error: null,
		direction,
		...patch,
	};
}

/** Ascending frame times for one direction, anchored at the playhead. */
function buildFrameTimes(
	timing: ClipTiming,
	startLocalMs: number,
	direction: "forward" | "backward",
): number[] {
	const frameMs = 1000 / timing.fps;
	const times: number[] = [];
	if (direction === "forward") {
		const end = Math.min(timing.durationMs, startLocalMs + MAX_TRACK_WINDOW_MS);
		for (let t = startLocalMs; t <= end + 1e-6; t += frameMs) {
			times.push(Math.round(t * 1000) / 1000);
			if (times.length >= MAX_TRACK_FRAMES) break;
		}
	} else {
		const end = Math.max(0, startLocalMs - MAX_TRACK_WINDOW_MS);
		for (let t = startLocalMs; t >= end - 1e-6; t -= frameMs) {
			times.push(Math.round(t * 1000) / 1000);
			if (times.length >= MAX_TRACK_FRAMES) break;
		}
	}
	if (times.length < 2) return [];
	return times;
}

interface DirectionRun {
	direction: "forward" | "backward";
	startLocalMs: number;
	keyframes: NativeMaskKeyframe[];
	lostReason: string | null;
	/** Mean inlier count across the tracked frames, or null when none. */
	confidence: number | null;
	unavailable: boolean;
	error: string | null;
}

/** Mean of the per-frame inlier counts the native tracker reports. */
function meanInliers(keyframes: NativeMaskKeyframe[]): number | null {
	if (keyframes.length === 0) return null;
	const total = keyframes.reduce((sum, k) => sum + (Number(k.inliers) || 0), 0);
	return total / keyframes.length;
}

async function runDirection(
	clipId: string,
	maskId: string,
	method: MaskTrackingMethod,
	timing: ClipTiming,
	startLocalMs: number,
	direction: "forward" | "backward",
	onProgress?: (progress: MaskTrackProgress) => void,
): Promise<DirectionRun> {
	const times = buildFrameTimes(timing, startLocalMs, direction);
	if (times.length === 0) {
		return {
			direction,
			startLocalMs,
			keyframes: [],
			lostReason: "not enough frames in this direction",
			confidence: null,
			unavailable: false,
			error: null,
		};
	}
	const result = await (async () => {
		try {
			return await nativeMaskTrackingClient.trackMask(
				{
					clipId,
					maskId,
					timesMs: times,
					sourceStartMs: timing.trimFromMs,
					sourceRate: timing.sourceRate,
					method,
				},
				(done, total) => onProgress?.({ done, total, direction }),
			);
		} catch (error) {
			return {
				failed: error instanceof Error ? error.message : String(error),
			} as const;
		}
	})();
	if (result && "failed" in result) {
		return {
			direction,
			startLocalMs,
			keyframes: [],
			lostReason: null,
			confidence: null,
			unavailable: false,
			error: result.failed,
		};
	}
	if (!result) {
		return {
			direction,
			startLocalMs,
			keyframes: [],
			lostReason: null,
			confidence: null,
			unavailable: true,
			error: null,
		};
	}
	return {
		direction,
		startLocalMs,
		keyframes: result.keyframes,
		lostReason: result.lostReason,
		confidence: meanInliers(result.keyframes),
		unavailable: false,
		error: null,
	};
}

/**
 * Track a mask from the playhead in one or both directions. Resolves (never
 * throws) with an honest status: tracking loss is reported, not papered over.
 */
export async function trackMask(
	clipId: string,
	maskId: string,
	method: MaskTrackingMethod = "position-scale-rotation",
	direction: MaskTrackDirection = "forward",
	onProgress?: (progress: MaskTrackProgress) => void,
): Promise<MaskTrackRunOutcome> {
	const timing = readClipTiming(clipId);
	if (!timing) return emptyOutcome(direction, { error: "Clip not found" });
	if (timing.durationMs <= 0) {
		return emptyOutcome(direction, { error: "Clip has no duration" });
	}
	const frameMs = 1000 / timing.fps;
	const startLocalMs = Math.min(
		Math.max(0, getClipLocalTimeMs(clipId)),
		Math.max(0, timing.durationMs - frameMs),
	);
	const directions: ("forward" | "backward")[] =
		direction === "both" ? ["forward", "backward"] : [direction];

	const runs: DirectionRun[] = [];
	for (const dir of directions) {
		const run = await runDirection(
			clipId,
			maskId,
			method,
			timing,
			startLocalMs,
			dir,
			onProgress,
		);
		runs.push(run);
		if (run.unavailable) return emptyOutcome(direction, { unavailable: true });
	}

	const trackedRuns = runs.filter((run) => run.keyframes.length > 0);
	if (trackedRuns.length === 0) {
		const failed = runs.find((run) => run.error);
		if (failed?.error) return emptyOutcome(direction, { error: failed.error });
		return emptyOutcome(direction, {
			lostReason: runs.find((r) => r.lostReason)?.lostReason ?? null,
			lastTrackedFrame: 0,
		});
	}

	writeMaskAffineTracks(clipId, maskId, runs);
	const lastRun = trackedRuns[trackedRuns.length - 1];
	const confidences = trackedRuns
		.map((run) => run.confidence)
		.filter((c): c is number => c !== null);
	return emptyOutcome(direction, {
		frames: trackedRuns.reduce((sum, run) => sum + run.keyframes.length, 0),
		lastTrackedFrame: lastRun.keyframes[lastRun.keyframes.length - 1]
			? Math.round(lastRun.keyframes[lastRun.keyframes.length - 1].time)
			: 0,
		confidence:
			confidences.length > 0
				? confidences.reduce((sum, c) => sum + c, 0) / confidences.length
				: null,
		lostReason:
			runs.find((r) => r.lostReason)?.lostReason ??
			runs.find((r) => r.error)?.error ??
			null,
	});
}

function writeMaskAffineTracks(
	clipId: string,
	maskId: string,
	runs: DirectionRun[],
): void {
	// New passes replace only their own time window; keys outside every
	// tracked window survive (a mask can be tracked in several passes, and a
	// backward pass legitimately covers negative offsets).
	const windows = runs
		.filter((run) => run.keyframes.length > 0)
		.map((run) => {
			const offsets = run.keyframes.map((k) => k.time);
			return {
				from: run.startLocalMs + Math.min(...offsets),
				to: run.startLocalMs + Math.max(...offsets),
			};
		});
	const inWindow = (time: number) =>
		windows.some((w) => time >= w.from - 1e-6 && time <= w.to + 1e-6);

	const existing = getKeyframesDirect()[clipId] ?? {};
	const tracks: Record<string, KeyframeTrack> = {};
	for (const suffix of MASK_TRACK_SUFFIXES) {
		const property = maskTrackProperty(maskId, suffix);
		const previous = existing[property] as KeyframeTrack | undefined;
		const kept = (previous?.keyframes ?? []).filter((k) => !inWindow(k.time));
		const added: Keyframe[] = [];
		for (const run of runs) {
			for (const k of run.keyframes) {
				added.push({
					id: nanoid(),
					time: run.startLocalMs + k.time,
					value: k[suffix],
					interpolation: "linear",
				});
			}
		}
		const merged = [...kept, ...added].sort((a, b) => a.time - b.time);
		// Two directions share the seed frame; keep one key per time.
		const deduped = merged.filter(
			(k, i) => i === 0 || Math.abs(k.time - merged[i - 1].time) > 1e-6,
		);
		tracks[property] = {
			property,
			keyframes: deduped,
			defaultValue: previous?.defaultValue ?? MASK_TRACK_DEFAULTS[suffix],
			valueTypeName: "number",
		};
	}
	// ONE dispatch for the whole run: the six affine channels only make sense
	// together, so they must enter (and leave) history together. Six separate
	// dispatches cost six native history entries — undoing a tracked run then
	// took six presses and, after the first, left the evaluator sampling a
	// half-rewound affine.
	void dispatchEditorCommand(setKeyframeTracks(clipId, tracks));
}

/** Move the playhead to the previous/next keyframe of the mask's path. */
export function seekToMaskKeyframe(
	clipId: string,
	maskId: string,
	direction: "prev" | "next",
): boolean {
	const timing = readClipTiming(clipId);
	if (!timing) return false;
	const track = getKeyframesDirect()[clipId]?.[maskTrackProperty(maskId, "tx")];
	if (!track || track.keyframes.length === 0) return false;
	const now = getClipLocalTimeMs(clipId);
	const times = track.keyframes.map((k) => k.time);
	const target =
		direction === "prev"
			? [...times].reverse().find((t) => t < now - 1e-6)
			: times.find((t) => t > now + 1e-6);
	if (target === undefined) return false;
	void dispatchEditorCommand(setPlayhead(timing.displayFrom + target));
	return true;
}

/** True when the mask has any tracked keyframes (for button enabled state). */
export function hasMaskTrack(clipId: string, maskId: string): boolean {
	const track = getKeyframesDirect()[clipId]?.[maskTrackProperty(maskId, "tx")];
	return !!track && track.keyframes.length > 0;
}

/** First tracked keyframe time (clip-local ms), or null when untracked. */
export function maskTrackSeedTimeMs(clipId: string, maskId: string): number | null {
	const track = getKeyframesDirect()[clipId]?.[maskTrackProperty(maskId, "tx")];
	if (!track || track.keyframes.length === 0) return null;
	return track.keyframes[0].time;
}

/**
 * Drop every affine channel of a mask. Called when the mask itself is
 * deleted so no orphan `mask.*` tracks are left in the project (and in the
 * native keyframe store) for an id that no longer exists.
 */
export function removeMaskTracks(clipId: string, maskId: string): void {
	const existing = getKeyframesDirect()[clipId];
	if (!existing) return;
	const properties = MASK_TRACK_SUFFIXES.map((suffix) => maskTrackProperty(maskId, suffix))
		.filter((property) => existing[property]);
	if (properties.length === 0) return;
	// One dispatch: a half-removed mask would leave orphan affine channels
	// behind for an id that no longer exists (and cost that many undo presses).
	void dispatchEditorCommand(removeKeyframeTracks(clipId, properties));
}
