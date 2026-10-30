/**
 * Timeline ↔ recording-source time mapping.
 *
 * The recording's telemetry and zoom regions are expressed in the source
 * recording's timebase. Octavius clips own a display window and a trim window,
 * so the mapping must use the same clock the media seek path uses:
 *
 *   source = trim.from + (timeline - display.from) * effectiveRate
 *
 * `effectiveRate` mirrors the Rust media path:
 *   max(0.0625, (timeRemap / 100) * playbackRate)
 *
 * `details.reverse` mirrors the result inside the trim window.
 */

export interface SourceClockClip {
	display: { from: number; to: number };
	trim: { from: number; to: number };
	details: Record<string, unknown>;
}

export function getEffectivePlaybackRate(
	details: Record<string, unknown>,
): number {
	const timeRemap =
		typeof details.timeRemap === "number" ? details.timeRemap : 100;
	const playbackRate =
		typeof details.playbackRate === "number" ? details.playbackRate : 1;
	return Math.max(0.0625, (timeRemap / 100) * Math.max(0, playbackRate));
}

export function isReversed(details: Record<string, unknown>): boolean {
	return details.reverse === true;
}

export function timelineToSourceMs(
	clip: SourceClockClip,
	timelineMs: number,
): number {
	const displayRelative = timelineMs - clip.display.from;
	const rate = getEffectivePlaybackRate(clip.details);
	const forward = clip.trim.from + displayRelative * rate;

	if (!isReversed(clip.details) || clip.trim.to <= clip.trim.from) {
		return forward;
	}

	const mirrored = clip.trim.to - (forward - clip.trim.from);
	return mirrored >= clip.trim.to ? clip.trim.to - 0.5 : mirrored;
}

export function sourceToTimelineMs(
	clip: SourceClockClip,
	sourceMs: number,
): number {
	const rate = getEffectivePlaybackRate(clip.details);
	const source = isReversed(clip.details)
		? clip.trim.to - (sourceMs - clip.trim.from)
		: sourceMs;
	return clip.display.from + (source - clip.trim.from) / rate;
}

/** Duration of source material covered by the clip's display window. */
export function sourceSpanMs(clip: SourceClockClip): number {
	return (
		Math.max(0, clip.display.to - clip.display.from) *
		getEffectivePlaybackRate(clip.details)
	);
}

export function sourceRange(clip: SourceClockClip): {
	from: number;
	to: number;
} {
	const from = timelineToSourceMs(clip, clip.display.from);
	const to = timelineToSourceMs(clip, clip.display.to);
	return { from: Math.min(from, to), to: Math.max(from, to) };
}

/**
 * Recordly `ClipRegion` semantics, preserved for projects that still carry
 * them. `sourceStartMs` defaults to `startMs`.
 */
export function getClipSourceStartMs(clip: {
	startMs: number;
	sourceStartMs?: number;
}): number {
	return Number.isFinite(clip.sourceStartMs)
		? (clip.sourceStartMs as number)
		: clip.startMs;
}

export function getClipSourceEndMs(clip: {
	startMs: number;
	endMs: number;
	sourceStartMs?: number;
	speed: number;
}): number {
	const displayDuration = Math.max(0, clip.endMs - clip.startMs);
	const speed = Number.isFinite(clip.speed) && clip.speed > 0 ? clip.speed : 1;
	return Math.round(getClipSourceStartMs(clip) + displayDuration * speed);
}

export function mapTimelineTimeToSourceTime(
	timeMs: number,
	clips: readonly {
		startMs: number;
		endMs: number;
		sourceStartMs?: number;
		speed: number;
	}[],
): number {
	const sorted = [...clips].sort((a, b) => a.startMs - b.startMs);
	for (const clip of sorted) {
		if (timeMs < clip.startMs || timeMs >= clip.endMs) continue;
		const speed = clip.speed > 0 ? clip.speed : 1;
		return Math.round(
			getClipSourceStartMs(clip) + (Math.round(timeMs) - clip.startMs) * speed,
		);
	}
	return Math.round(timeMs);
}

export function findClipRegionAt<T extends { startMs: number; endMs: number }>(
	timeMs: number,
	clips: readonly T[],
): T | null {
	return (
		clips.find((clip) => timeMs >= clip.startMs && timeMs < clip.endMs) ?? null
	);
}
