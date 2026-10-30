/**
 * Cursor loop telemetry and displayed-timeline window.
 *
 * Clean-room port of the reference loop builder: compresses the recorded cursor
 * path into the visible window, then appends an eased return to the starting
 * position plus a settle hold so a looping recording has no visible jump.
 */

import { interpolateCursorPosition } from "./cursor";
import type { CursorTelemetryPoint, TrimRegion } from "./types";

export const LOOP_CURSOR_FREEZE_DURATION_MS = 670;
export const LOOP_CURSOR_RETURN_STEPS = 20;
export const LOOP_CURSOR_SETTLE_DURATION_MS = 120;
export const CURSOR_TRAILING_MOVEMENT_EPSILON = 0.0015;

function clamp(value: number, min: number, max: number): number {
	return Math.min(max, Math.max(min, value));
}

function isClickLike(
	interactionType: CursorTelemetryPoint["interactionType"],
): boolean {
	return (
		interactionType === "click" ||
		interactionType === "double-click" ||
		interactionType === "right-click" ||
		interactionType === "middle-click"
	);
}

function findFirstStableCursorType(
	samples: CursorTelemetryPoint[],
): CursorTelemetryPoint["cursorType"] {
	for (const sample of samples) {
		if (!sample.cursorType) continue;
		if (isClickLike(sample.interactionType)) continue;
		return sample.cursorType;
	}
	return samples[0]?.cursorType ?? "arrow";
}

function easeOutQuint(progress: number): number {
	return 1 - (1 - progress) ** 5;
}

function findLastMovingSampleTime(samples: CursorTelemetryPoint[]): number {
	if (samples.length <= 1) return samples[0]?.timeMs ?? 0;
	for (let index = samples.length - 1; index > 0; index -= 1) {
		const curr = samples[index];
		const prev = samples[index - 1];
		if (
			Math.hypot(curr.cx - prev.cx, curr.cy - prev.cy) >
			CURSOR_TRAILING_MOVEMENT_EPSILON
		) {
			return curr.timeMs;
		}
	}
	return samples[samples.length - 1].timeMs;
}

function findLatestSample(
	samples: CursorTelemetryPoint[],
	timeMs: number,
): CursorTelemetryPoint | null {
	if (samples.length === 0) return null;
	let lo = 0;
	let hi = samples.length - 1;
	while (lo < hi) {
		const mid = Math.ceil((lo + hi) / 2);
		if (samples[mid].timeMs <= timeMs) lo = mid;
		else hi = mid - 1;
	}
	return samples[lo]?.timeMs <= timeMs ? samples[lo] : null;
}

function findLatestStableCursorType(
	samples: CursorTelemetryPoint[],
	timeMs: number,
): CursorTelemetryPoint["cursorType"] {
	let lo = 0;
	let hi = samples.length - 1;
	while (lo < hi) {
		const mid = Math.ceil((lo + hi) / 2);
		if (samples[mid].timeMs <= timeMs) lo = mid;
		else hi = mid - 1;
	}
	for (let index = lo; index >= 0; index -= 1) {
		const sample = samples[index];
		if (sample.timeMs > timeMs) continue;
		if (!sample.cursorType) continue;
		if (isClickLike(sample.interactionType)) continue;
		return sample.cursorType;
	}
	return findLatestSample(samples, timeMs)?.cursorType ?? "arrow";
}

/**
 * Build loop-ready telemetry. Times stay in source-time coordinates so cursor
 * lookups using the source clock remain correct for any timeline window.
 */
export function buildLoopedCursorTelemetry(
	samples: CursorTelemetryPoint[],
	totalDurationMs: number,
	timelineStartMs = 0,
): CursorTelemetryPoint[] {
	if (!samples || samples.length === 0) return [];

	const timelineEndMs = Math.max(0, Math.round(totalDurationMs));
	const timelineStartClampedMs = clamp(
		Math.round(timelineStartMs),
		0,
		timelineEndMs,
	);
	if (timelineEndMs <= timelineStartClampedMs) return samples;

	const boundedSamples = samples.filter(
		(sample) =>
			sample.timeMs >= timelineStartClampedMs && sample.timeMs <= timelineEndMs,
	);
	if (boundedSamples.length === 0) return samples;

	const firstSample = boundedSamples[0];
	const lastSample = boundedSamples[boundedSamples.length - 1];
	const maxFreezeWindowMs = timelineEndMs - firstSample.timeMs;
	if (maxFreezeWindowMs <= 1) return boundedSamples;

	const freezeDurationMs = Math.min(
		LOOP_CURSOR_FREEZE_DURATION_MS,
		maxFreezeWindowMs,
	);
	const motionEndMs = timelineEndMs - freezeDurationMs;
	const settleDurationMs = Math.min(
		LOOP_CURSOR_SETTLE_DURATION_MS,
		Math.max(0, freezeDurationMs - 1),
	);
	const returnMotionDurationMs = Math.max(
		1,
		freezeDurationMs - settleDurationMs,
	);
	const sourceStartMs = firstSample.timeMs;
	const sourceEndMs = Math.max(
		sourceStartMs,
		findLastMovingSampleTime(boundedSamples),
	);
	const sourceDurationMs = Math.max(1, sourceEndMs - sourceStartMs);
	const motionDurationMs = Math.max(1, motionEndMs - timelineStartClampedMs);
	const startingCursorType = findFirstStableCursorType(boundedSamples);

	const loopedSamples: CursorTelemetryPoint[] = [
		{
			...firstSample,
			timeMs: timelineStartClampedMs,
			interactionType: undefined,
			cursorType: startingCursorType,
		},
	];

	for (const sample of boundedSamples) {
		const progress = clamp(
			(sample.timeMs - sourceStartMs) / sourceDurationMs,
			0,
			1,
		);
		const mappedTimeMs = Math.round(
			timelineStartClampedMs + motionDurationMs * progress,
		);
		const previous = loopedSamples[loopedSamples.length - 1];
		if (mappedTimeMs <= previous.timeMs) {
			loopedSamples[loopedSamples.length - 1] = {
				...sample,
				timeMs: previous.timeMs,
			};
			continue;
		}
		loopedSamples.push({ ...sample, timeMs: mappedTimeMs });
	}

	const returnStartPoint = interpolateCursorPosition(
		loopedSamples,
		motionEndMs,
	) ?? {
		cx: lastSample.cx,
		cy: lastSample.cy,
	};
	const returnStartCursorType = findLatestStableCursorType(
		loopedSamples,
		motionEndMs,
	);

	for (let step = 0; step <= LOOP_CURSOR_RETURN_STEPS; step += 1) {
		const progress = step / LOOP_CURSOR_RETURN_STEPS;
		const easedProgress = easeOutQuint(progress);
		const timeMs = Math.round(motionEndMs + returnMotionDurationMs * progress);
		loopedSamples.push({
			timeMs,
			cx:
				returnStartPoint.cx +
				(firstSample.cx - returnStartPoint.cx) * easedProgress,
			cy:
				returnStartPoint.cy +
				(firstSample.cy - returnStartPoint.cy) * easedProgress,
			interactionType: progress > 0 ? "move" : undefined,
			cursorType:
				progress >= 1
					? startingCursorType
					: progress <= 0
						? returnStartCursorType
						: undefined,
		});
	}

	if (settleDurationMs > 0) {
		const settleSteps = Math.max(
			2,
			Math.round(
				(settleDurationMs / LOOP_CURSOR_FREEZE_DURATION_MS) *
					LOOP_CURSOR_RETURN_STEPS,
			),
		);
		const settleStartMs = motionEndMs + returnMotionDurationMs;
		for (let step = 1; step <= settleSteps; step += 1) {
			const progress = step / settleSteps;
			loopedSamples.push({
				timeMs: Math.round(settleStartMs + settleDurationMs * progress),
				cx: firstSample.cx,
				cy: firstSample.cy,
				interactionType: "move",
				cursorType: startingCursorType,
			});
		}
	}

	return loopedSamples;
}

/** Visible window of the source after trimming, as `{ startMs, endMs }`. */
export function getDisplayedTimelineWindowMs(
	totalDurationMs: number,
	trimRegions: TrimRegion[],
): { startMs: number; endMs: number } {
	const durationMs = Math.max(0, Math.round(totalDurationMs));
	if (durationMs <= 0) return { startMs: 0, endMs: 0 };
	if (!trimRegions || trimRegions.length === 0)
		return { startMs: 0, endMs: durationMs };

	const sortedTrimRegions = trimRegions
		.map((region) => ({
			startMs: clamp(Math.round(region.startMs), 0, durationMs),
			endMs: clamp(Math.round(region.endMs), 0, durationMs),
		}))
		.filter((region) => region.endMs > region.startMs)
		.sort((a, b) => a.startMs - b.startMs);

	if (sortedTrimRegions.length === 0) return { startMs: 0, endMs: durationMs };

	let cursorMs = 0;
	let firstVisibleStartMs: number | null = null;
	let lastVisibleEndMs = 0;

	for (const trimRegion of sortedTrimRegions) {
		if (trimRegion.startMs > cursorMs) {
			if (firstVisibleStartMs === null) firstVisibleStartMs = cursorMs;
			lastVisibleEndMs = trimRegion.startMs;
		}
		cursorMs = Math.max(cursorMs, trimRegion.endMs);
	}

	if (cursorMs < durationMs) {
		if (firstVisibleStartMs === null) firstVisibleStartMs = cursorMs;
		lastVisibleEndMs = durationMs;
	}

	const clampedEndMs = clamp(lastVisibleEndMs, 0, durationMs);
	const clampedStartMs = clamp(firstVisibleStartMs ?? 0, 0, clampedEndMs);
	return { startMs: clampedStartMs, endMs: clampedEndMs };
}

export function getDisplayedTimelineEndMs(
	totalDurationMs: number,
	trimRegions: TrimRegion[],
): number {
	return getDisplayedTimelineWindowMs(totalDurationMs, trimRegions).endMs;
}
