/**
 * Mask Path tracking actions (MaskEditor track buttons).
 * Writes six affine channels into the keyframe engine (`mask.{maskId}.{a|b|c|d|tx|ty}`).
 */
import { dispatchEditorCommand } from "../../bridge/dispatch-facade";
import { setKeyframeTracks, removeKeyframeTracks } from "../../engine/commands";
import { seekToTimeMs } from "../../player/native-seek";
import { nanoid } from "../../engine/engine-core";
import type { Keyframe, KeyframeTrack } from "../../engine/keyframe-engine";
import { getClipLocalTimeMs } from "../../engine/clip-time";
import { getKeyframesDirect } from "../../store/use-keyframe-store";
import {
	MASK_TRACK_DEFAULTS,
	MASK_TRACK_SUFFIXES,
	maskTrackProperty,
} from "../../player/mask-tracking";
import type { DirectionRun } from "./mask-tracking-run";
import { readClipTiming } from "./mask-tracking-run";

// Re-export tracking orchestration & runner types and functions
export {
	trackMask,
	trackVosMask,
	runDirection,
	buildFrameTimes,
	readClipTiming,
	emptyOutcome,
	type MaskTrackDirection,
	type MaskTrackProgress,
	type MaskTrackRunOutcome,
	type VosTrackRunOutcome,
	type ClipTiming,
	type DirectionRun,
} from "./mask-tracking-run";

export function writeMaskAffineTracks(
	clipId: string,
	maskId: string,
	runs: DirectionRun[],
): void {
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
		// Keep user-authored keys inside window, drop only tracking-generated keys
		const kept = (previous?.keyframes ?? []).filter(
			(k) => !inWindow(k.time) || (k as { source?: string }).source !== "tracking",
		);
		const added: Keyframe[] = [];
		for (const run of runs) {
			for (const k of run.keyframes) {
				added.push({
					id: nanoid(),
					time: run.startLocalMs + k.time,
					value: k[suffix],
					interpolation: "linear",
					source: "tracking",
				});
			}
		}
		const merged = [...kept, ...added].sort((a, b) => a.time - b.time);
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
	void dispatchEditorCommand(setKeyframeTracks(clipId, tracks));
}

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
	// PLAY-001A: authoritative seek pathway (store + native seeks).
	seekToTimeMs((cmd) => { void dispatchEditorCommand(cmd); }, timing.displayFrom + target);
	return true;
}

export function hasMaskTrack(clipId: string, maskId: string): boolean {
	const track = getKeyframesDirect()[clipId]?.[maskTrackProperty(maskId, "tx")];
	return !!track && track.keyframes.length > 0;
}

export function maskTrackSeedTimeMs(clipId: string, maskId: string): number | null {
	const track = getKeyframesDirect()[clipId]?.[maskTrackProperty(maskId, "tx")];
	if (!track || track.keyframes.length === 0) return null;
	return track.keyframes[0].time;
}

export function removeMaskTracks(clipId: string, maskId: string): void {
	const existing = getKeyframesDirect()[clipId];
	if (!existing) return;
	const properties = MASK_TRACK_SUFFIXES.map((suffix) => maskTrackProperty(maskId, suffix))
		.filter((property) => existing[property]);
	if (properties.length === 0) return;
	void dispatchEditorCommand(removeKeyframeTracks(clipId, properties));
}

export function invalidateDownstreamTracking(clipId: string, maskId: string, fromLocalMs: number): void {
	const existing = getKeyframesDirect()[clipId];
	if (!existing) return;
	const tracks: Record<string, KeyframeTrack> = {};
	for (const suffix of MASK_TRACK_SUFFIXES) {
		const prop = maskTrackProperty(maskId, suffix);
		const track = existing[prop];
		if (track) {
			tracks[prop] = {
				...track,
				keyframes: track.keyframes.filter((k) => {
					if (k.time < fromLocalMs - 1e-6) return true;
					// Preserve user-authored keyframes, prune only tracking-generated downstream keys
					return (k as { source?: string }).source !== "tracking";
				}),
			};
		}
	}
	if (Object.keys(tracks).length > 0) {
		void dispatchEditorCommand(setKeyframeTracks(clipId, tracks));
	}
}
