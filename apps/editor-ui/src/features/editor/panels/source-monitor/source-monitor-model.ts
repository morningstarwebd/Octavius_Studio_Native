/**
 * source-monitor-model.ts — pure Source Monitor math (no store, no IPC).
 *
 * Time-domain honesty (plan §5.4): source ranges are stored as ms
 * (consistent with Clip.trim); frame-accurate semantics come from
 * snapping marks to source frame boundaries at mark time using the
 * asset's own fps. VFR assets keep delivered-PTS positions unsnapped.
 */

export const UNKNOWN_TIMECODE = "--:--:--:--";
const DEFAULT_FPS = 25;

/** Format source ms as HH:MM:SS:FF at the asset's frame rate. */
export function formatSourceTimecode(
	ms: number | null | undefined,
	fps: number,
): string {
	if (ms == null || !Number.isFinite(ms) || ms < 0) return UNKNOWN_TIMECODE;
	const rate = fps > 0 ? fps : DEFAULT_FPS;
	const totalFrames = Math.round((ms / 1000) * rate);
	const frames = totalFrames % Math.round(rate);
	const totalSeconds = Math.floor(totalFrames / Math.round(rate));
	const seconds = totalSeconds % 60;
	const totalMinutes = Math.floor(totalSeconds / 60);
	const minutes = totalMinutes % 60;
	const hours = Math.floor(totalMinutes / 60);
	const pad = (n: number) => String(n).padStart(2, "0");
	return `${pad(hours)}:${pad(minutes)}:${pad(seconds)}:${pad(frames)}`;
}

export function frameNumberAt(ms: number, fps: number): number {
	const rate = fps > 0 ? fps : DEFAULT_FPS;
	return Math.max(0, Math.round((ms / 1000) * rate));
}

export function totalFrames(durationMs: number, fps: number): number {
	if (!Number.isFinite(durationMs) || durationMs <= 0) return 0;
	return frameNumberAt(durationMs, fps);
}

/** Snap a source time to the nearest source-frame boundary, in ms. */
export function snapMsToFrame(ms: number, fps: number): number {
	const rate = fps > 0 ? fps : DEFAULT_FPS;
	return (Math.round((ms / 1000) * rate) * 1000) / rate;
}

export function clampMs(ms: number, durationMs: number): number {
	if (!Number.isFinite(ms)) return 0;
	return Math.min(Math.max(0, ms), Math.max(0, durationMs));
}

/** The shuttle ladder: repeated J/L presses step along it (Premiere shape). */
export const SHUTTLE_RATES: readonly number[] = [-4, -2, -1, 1, 2, 4];

export function nextShuttleRate(current: number, direction: 1 | -1): number {
	if (direction > 0) {
		if (current < 1) return 1;
		if (current < 2) return 2;
		return 4;
	}
	if (current > -1) return -1;
	if (current > -2) return -2;
	return -4;
}

export interface SourceRange {
	fromMs: number;
	toMs: number;
}

/**
 * Effective selection: explicit In/Out when both are set and ordered,
 * otherwise the full asset range. Marks are never silently submitted.
 */
export function effectiveRange(
	inMs: number | undefined,
	outMs: number | undefined,
	durationMs: number,
): SourceRange {
	const duration = Math.max(0, durationMs);
	if (
		inMs != null &&
		outMs != null &&
		Number.isFinite(inMs) &&
		Number.isFinite(outMs) &&
		outMs > inMs
	) {
		return { fromMs: clampMs(inMs, duration), toMs: clampMs(outMs, duration) };
	}
	return { fromMs: 0, toMs: duration };
}

export function rangeDurationMs(range: SourceRange): number {
	return Math.max(0, range.toMs - range.fromMs);
}

// ─── Source patching (Phase 3, plan §7.4) ────────────────────────────────────

import type { SourceStreamInfoDto } from "./source-monitor-actions";

export interface PatchingState {
	/** Undefined = first video stream, when one exists. */
	videoStreamIndex?: number;
	/** Undefined = first audio stream only. Empty = no audio. */
	audioStreamIndices?: number[];
	videoDestTrackId?: string;
	audioDestTrackIds: Record<number, string>;
}

export const EMPTY_PATCHING: PatchingState = { audioDestTrackIds: {} };

export interface PatchTrack {
	id: string;
	type: string;
	locked?: boolean;
	pairedTrackId?: string;
	order?: number;
	name?: string;
}

export interface ResolvedPatching {
	video?: { streamIndex: number; trackId: string };
	audio: { streamIndex: number; trackId: string }[];
}

export type PatchingResolution =
	| { ok: true; resolved: ResolvedPatching }
	| { ok: false; error: string };

function byOrder(tracks: PatchTrack[]): PatchTrack[] {
	return [...tracks].sort(
		(a, b) => (a.order ?? 0) - (b.order ?? 0) || a.id.localeCompare(b.id),
	);
}

/** Default destination tracks: first unlocked lane of each kind in the active sequence. */
export function defaultTargets(
	tracks: Record<string, PatchTrack>,
	sequenceTrackIds: string[],
): { videoTrackId?: string; audioTrackId?: string } {
	const inSeq = sequenceTrackIds
		.map((id) => tracks[id])
		.filter((t): t is PatchTrack => Boolean(t));
	const video = byOrder(inSeq.filter((t) => t.type === "video" && !t.locked))[0];
	const audio = byOrder(inSeq.filter((t) => t.type === "audio" && !t.locked))[0];
	return { videoTrackId: video?.id, audioTrackId: audio?.id };
}

/**
 * Resolve patching to concrete stream→track placements. Each enabled
 * stream is validated independently (unknown stream / lane mismatch /
 * locked / duplicate destination); the first failure rejects the whole
 * resolution — partial edits are impossible by construction (§7.4).
 */
export function resolvePatching(
	tracks: Record<string, PatchTrack>,
	sequenceTrackIds: string[],
	streams: SourceStreamInfoDto[],
	patching: PatchingState,
): PatchingResolution {
	const videoStreams = streams.filter((s) => s.kind === "video");
	const audioStreams = streams.filter((s) => s.kind === "audio");
	const defaults = defaultTargets(tracks, sequenceTrackIds);
	const claimed = new Set<string>();
	const fail = (code: string, detail: string): PatchingResolution => ({
		ok: false,
		error: `${code}: ${detail}`,
	});

	let video: ResolvedPatching["video"];
	const wantedVideo =
		patching.videoStreamIndex === -1
			? undefined
			: (patching.videoStreamIndex ??
				(videoStreams.find((s) => s.default)?.index ?? videoStreams[0]?.index));
	if (wantedVideo != null) {
		const stream = videoStreams.find((s) => s.index === wantedVideo);
		if (!stream) return fail("UnknownStream", `video stream ${wantedVideo} not in source`);
		const trackId = patching.videoDestTrackId ?? defaults.videoTrackId;
		if (!trackId) return fail("NoVideoDestination", "no unlocked video track available");
		const track = tracks[trackId];
		if (!track || track.type !== "video") {
			return fail("LaneTypeMismatch", `track ${trackId} is not a video lane`);
		}
		if (track.locked) return fail("TrackLocked", `track ${track.name ?? trackId} is locked`);
		if (!sequenceTrackIds.includes(trackId)) {
			return fail("TrackNotInSequence", `track ${trackId} is not in the active sequence`);
		}
		if (claimed.has(trackId)) return fail("DuplicateDestination", `track ${trackId} claimed twice`);
		claimed.add(trackId);
		video = { streamIndex: stream.index, trackId };
	}

	const wantedAudio =
		patching.audioStreamIndices ??
		(audioStreams.length > 0
			? [(audioStreams.find((s) => s.default)?.index ?? audioStreams[0].index)]
			: []);
	const audio: ResolvedPatching["audio"] = [];
	for (const streamIndex of wantedAudio) {
		const stream = audioStreams.find((s) => s.index === streamIndex);
		if (!stream) return fail("UnknownStream", `audio stream ${streamIndex} not in source`);
		const pairedId = video ? tracks[video.trackId]?.pairedTrackId : undefined;
		const paired =
			pairedId && tracks[pairedId]?.type === "audio" && !tracks[pairedId]?.locked
				? pairedId
				: undefined;
		const trackId =
			patching.audioDestTrackIds[streamIndex] ?? paired ?? defaults.audioTrackId;
		if (!trackId) return fail("NoAudioDestination", "no unlocked audio track available");
		const track = tracks[trackId];
		if (!track || track.type !== "audio") {
			return fail("LaneTypeMismatch", `track ${trackId} is not an audio lane`);
		}
		if (track.locked) return fail("TrackLocked", `track ${track.name ?? trackId} is locked`);
		if (!sequenceTrackIds.includes(trackId)) {
			return fail("TrackNotInSequence", `track ${trackId} is not in the active sequence`);
		}
		if (claimed.has(trackId)) return fail("DuplicateDestination", `track ${trackId} claimed twice`);
		claimed.add(trackId);
		audio.push({ streamIndex: stream.index, trackId });
	}

	if (!video && audio.length === 0) {
		return fail("NothingToPlace", "no enabled source streams");
	}
	return { ok: true, resolved: { video, audio } };
}
