/**
 * Clip-region sequence and speed mapping.
 *
 * Clean-room port of the reference clip sequence model: source in-points that
 * survive ripple edits, gap closing, reordering, timeline/source time mapping,
 * trim<->clip conversion and blocked-aware speed changes.
 *
 * The speed-change planner lives in the `clip-speed` sibling module; this file
 * is the public entry point for the domain.
 */

import { safeSpeed } from "./clip-speed";
import { getClipSourceEndMs, getClipSourceStartMs } from "./time-map";
import type { ClipRegion, TrimRegion } from "./types";

export { formatClipSpeedLabel, planClipSpeedChange } from "./clip-speed";
export type {
	BlockedClipSpeedChange,
	ClipSpeedChangeBlockReason,
	ClipSpeedChangePlan,
} from "./clip-speed";

export function sortClipRegions(clips: ClipRegion[]): ClipRegion[] {
	return [...clips].sort((left, right) => left.startMs - right.startMs);
}

export function getTimelineDurationMs(
	clips: ClipRegion[],
	sourceDurationMs: number,
): number {
	const baseDurationMs = Math.max(0, Math.round(sourceDurationMs));
	if (clips.length === 0) return baseDurationMs;
	return clips.reduce(
		(durationMs, clip) =>
			Math.max(durationMs, Math.max(0, Math.round(clip.endMs))),
		0,
	);
}

function mapNearestClipBoundary(
	timeMs: number,
	clips: ClipRegion[],
	from: "timeline" | "source",
): number {
	let nearestTimeMs = Math.round(timeMs);
	let nearestDistance = Number.POSITIVE_INFINITY;
	for (const clip of clips) {
		const boundaries: Array<[number, number]> = [
			[clip.startMs, getClipSourceStartMs(clip)],
			[clip.endMs, getClipSourceEndMs(clip)],
		];
		for (const [timelineTimeMs, sourceTimeMs] of boundaries) {
			const inputTimeMs = from === "timeline" ? timelineTimeMs : sourceTimeMs;
			const distance = Math.abs(timeMs - inputTimeMs);
			if (distance < nearestDistance) {
				nearestDistance = distance;
				nearestTimeMs = Math.round(
					from === "timeline" ? sourceTimeMs : timelineTimeMs,
				);
			}
		}
	}
	return nearestTimeMs;
}

export function mapSourceTimeToTimelineTime(
	timeMs: number,
	clips: ClipRegion[],
): number {
	const roundedTimeMs = Math.round(timeMs);
	const sortedClips = sortClipRegions(clips);
	for (const clip of sortedClips) {
		const sourceStartMs = getClipSourceStartMs(clip);
		const sourceEndMs = getClipSourceEndMs(clip);
		if (timeMs < sourceStartMs || timeMs >= sourceEndMs) continue;
		return Math.round(
			clip.startMs + (roundedTimeMs - sourceStartMs) / safeSpeed(clip),
		);
	}
	if (sortedClips.length === 0) return roundedTimeMs;
	return mapNearestClipBoundary(roundedTimeMs, sortedClips, "source");
}

export function findClipAtTimelineTime(
	timeMs: number,
	clips: ClipRegion[],
): ClipRegion | null {
	return (
		sortClipRegions(clips).find(
			(clip) => timeMs >= clip.startMs && timeMs < clip.endMs,
		) ?? null
	);
}

/** Primary footage is a sequence: source in-points survive every ripple edit. */
export function packClipSequence(clips: ClipRegion[]): ClipRegion[] {
	let cursor = 0;
	return clips.map((clip) => {
		const duration = clip.endMs - clip.startMs;
		const next =
			clip.startMs === cursor
				? clip
				: {
						...clip,
						sourceStartMs: getClipSourceStartMs(clip),
						startMs: cursor,
						endMs: cursor + duration,
					};
		cursor += duration;
		return next;
	});
}

export function closeClipGaps(clips: ClipRegion[]): ClipRegion[] {
	return packClipSequence(sortClipRegions(clips));
}

/** Insert by sequence index, independent of temporarily overlapping drag positions. */
export function reorderClipSequence(
	clips: ClipRegion[],
	id: string,
	sequenceIndex: number,
): ClipRegion[] {
	const ordered = sortClipRegions(clips);
	const activeIndex = ordered.findIndex((clip) => clip.id === id);
	if (activeIndex < 0 || !Number.isFinite(sequenceIndex))
		return closeClipGaps(clips);
	const [active] = ordered.splice(activeIndex, 1);
	ordered.splice(
		Math.max(0, Math.min(ordered.length, Math.round(sequenceIndex))),
		0,
		active,
	);
	return packClipSequence(ordered);
}

function mapWithinClip(
	time: number,
	before: ClipRegion,
	after: ClipRegion,
): number {
	const source =
		getClipSourceStartMs(before) + (time - before.startMs) * safeSpeed(before);
	return Math.round(
		Math.max(
			after.startMs,
			Math.min(
				after.endMs,
				after.startMs +
					(source - getClipSourceStartMs(after)) / safeSpeed(after),
			),
		),
	);
}

/** Map an anchor directly: rounding a tiny synthetic span can erase valid anchors. */
export function mapClipSequenceTime(
	time: number,
	before: ClipRegion[],
	after: ClipRegion[],
): number {
	if (before.length === 0) return time;
	const sorted = sortClipRegions(before);
	const owner = sorted.find(
		(clip) => time >= clip.startMs && time < clip.endMs,
	);
	const next = owner && after.find((clip) => clip.id === owner.id);
	if (owner && next) return mapWithinClip(time, owner, next);

	const beforeEnd = Math.max(...before.map((clip) => clip.endMs));
	const afterEnd = Math.max(0, ...after.map((clip) => clip.endMs));
	// Independently timed content beyond footage keeps its distance from the end.
	if (time >= beforeEnd) return Math.round(afterEnd + time - beforeEnd);
	const following = sorted.find(
		(clip) =>
			clip.startMs >= time && after.some((nextClip) => nextClip.id === clip.id),
	);
	return following
		? (after.find((clip) => clip.id === following.id) as ClipRegion).startMs
		: afterEnd;
}

/** Imported audio keeps its duration while its timeline anchor follows the edit. */
export function rippleRegionAnchors<
	T extends { startMs: number; endMs: number },
>(regions: T[], before: ClipRegion[], after: ClipRegion[]): T[] {
	return regions.map((region) => {
		const startMs = mapClipSequenceTime(region.startMs, before, after);
		return {
			...region,
			startMs,
			endMs: startMs + region.endMs - region.startMs,
		};
	});
}

/** Map the retained footage covered by each connected effect through a sequence edit. */
export function rippleRegions<T extends { startMs: number; endMs: number }>(
	regions: T[],
	before: ClipRegion[],
	after: ClipRegion[],
): T[] {
	return regions.flatMap((region) => {
		const retainedSpans = before.flatMap((clip) => {
			const next = after.find((candidate) => candidate.id === clip.id);
			const start = Math.max(region.startMs, clip.startMs);
			const end = Math.min(region.endMs, clip.endMs);
			if (!next || end <= start) return [];
			const startMs = mapWithinClip(start, clip, next);
			const endMs = mapWithinClip(end, clip, next);
			return endMs > startMs ? [{ startMs, endMs }] : [];
		});
		if (retainedSpans.length === 0) return [];
		// Reordering can reverse the original endpoints; keep every retained segment
		// instead of deleting the effect because its endpoints inverted.
		const startMs = Math.min(...retainedSpans.map((span) => span.startMs));
		const endMs = Math.max(...retainedSpans.map((span) => span.endMs));
		return [{ ...region, startMs, endMs }];
	});
}

/** Convert clip regions (kept segments) to trim regions (gaps to remove). */
export function clipsToTrims(
	clips: ClipRegion[],
	totalDurationMs: number,
): TrimRegion[] {
	if (clips.length === 0) return [];
	const coveredSpans = clips
		.map((clip) => ({
			startMs: getClipSourceStartMs(clip),
			endMs: getClipSourceEndMs(clip),
		}))
		.filter((span) => span.endMs > span.startMs)
		.sort((left, right) => left.startMs - right.startMs);
	const trims: TrimRegion[] = [];
	let cursor = 0;
	let trimId = 1;
	for (const span of coveredSpans) {
		if (span.startMs > cursor) {
			trims.push({
				id: `trim-gap-${trimId++}`,
				startMs: cursor,
				endMs: span.startMs,
			});
		}
		cursor = Math.max(cursor, span.endMs);
	}
	if (cursor < totalDurationMs) {
		trims.push({
			id: `trim-gap-${trimId++}`,
			startMs: cursor,
			endMs: totalDurationMs,
		});
	}
	return trims;
}

/** Convert legacy trim regions to clip regions (complement). */
export function trimsToClips(
	trims: TrimRegion[],
	totalDurationMs: number,
): ClipRegion[] {
	if (trims.length === 0)
		return [{ id: "clip-1", startMs: 0, endMs: totalDurationMs, speed: 1 }];
	const sorted = [...trims].sort((a, b) => a.startMs - b.startMs);
	const clips: ClipRegion[] = [];
	let cursor = 0;
	let clipId = 1;
	for (const trim of sorted) {
		if (trim.startMs > cursor) {
			clips.push({
				id: `clip-${clipId++}`,
				startMs: cursor,
				endMs: trim.startMs,
				speed: 1,
			});
		}
		cursor = trim.endMs;
	}
	if (cursor < totalDurationMs) {
		clips.push({
			id: `clip-${clipId++}`,
			startMs: cursor,
			endMs: totalDurationMs,
			speed: 1,
		});
	}
	return clips;
}

/**
 * Extend the single auto-generated full-track clip when the recording grows.
 * Returns null when the project no longer matches that shape.
 */
export function extendAutoFullTrackClip(
	clips: ClipRegion[],
	autoClipId: string | null,
	previousAutoEndMs: number | null,
	nextTotalDurationMs: number,
): ClipRegion[] | null {
	if (
		!autoClipId ||
		!Number.isFinite(previousAutoEndMs) ||
		!Number.isFinite(nextTotalDurationMs) ||
		nextTotalDurationMs <= (previousAutoEndMs ?? 0) ||
		clips.length !== 1
	) {
		return null;
	}
	const [clip] = clips;
	if (
		clip.id !== autoClipId ||
		clip.startMs !== 0 ||
		clip.speed !== 1 ||
		clip.endMs !== previousAutoEndMs
	) {
		return null;
	}
	return [{ ...clip, endMs: nextTotalDurationMs }];
}
