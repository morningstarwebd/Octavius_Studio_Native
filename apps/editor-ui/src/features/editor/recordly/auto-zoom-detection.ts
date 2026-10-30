/**
 * Interaction-detection half of the auto-zoom engine, split out of
 * `auto-zoom.ts`: telemetry normalisation, dwell detection, post-click
 * classification and candidate building.
 */

import type {
	CursorInteractionType,
	CursorTelemetryPoint,
	ZoomFocus,
} from "./types";

export const MIN_DWELL_DURATION_MS = 450;
export const MAX_DWELL_DURATION_MS = 2600;
export const DWELL_MOVE_THRESHOLD = 0.02;
export const MIN_FRESH_RECORDING_AUTO_ZOOM_SOURCE_ASPECT_RATIO = 1.2;

const EXPLICIT_CLICK_TYPES: ReadonlySet<CursorInteractionType> = new Set([
	"click",
	"double-click",
	"right-click",
	"middle-click",
]);

export interface ZoomDwellCandidate {
	centerTimeMs: number;
	focus: ZoomFocus;
	strength: number;
}

export type InteractionKind =
	| "dwell"
	| "click-like"
	| "double-click-like"
	| "text-focus-like"
	| "dropdown-open"
	| "text-selection"
	| "text-field-click";

export interface CursorInteractionCandidate extends ZoomDwellCandidate {
	kind: InteractionKind;
	source: "explicit" | "heuristic";
}

export function isExplicitClickType(
	interactionType: CursorInteractionType | undefined,
): interactionType is CursorInteractionType {
	return (
		typeof interactionType === "string" &&
		EXPLICIT_CLICK_TYPES.has(interactionType)
	);
}

/**
 * Window capture on Windows legitimately yields portrait or near-square
 * sources; telemetry is already normalised to that window, so aspect ratio must
 * not suppress interaction-based zooms there.
 */
export function shouldAutoApplyFreshRecordingZoomsForSource(
	sourceWidth?: number,
	sourceHeight?: number,
	platform?: string,
): boolean {
	if (platform === "win32") return true;
	if (
		!Number.isFinite(sourceWidth) ||
		!Number.isFinite(sourceHeight) ||
		(sourceWidth ?? 0) <= 0 ||
		(sourceHeight ?? 0) <= 0
	) {
		return true;
	}
	return (
		(sourceWidth as number) / (sourceHeight as number) >=
		MIN_FRESH_RECORDING_AUTO_ZOOM_SOURCE_ASPECT_RATIO
	);
}

function clamp01(value: number): number {
	return Math.max(0, Math.min(value, 1));
}

function normalizeTelemetrySample(
	sample: CursorTelemetryPoint,
	totalMs: number,
): CursorTelemetryPoint {
	return {
		timeMs: Math.max(0, Math.min(sample.timeMs, totalMs)),
		cx: clamp01(sample.cx),
		cy: clamp01(sample.cy),
		interactionType: sample.interactionType,
		cursorType: sample.cursorType,
	};
}

function applyCursorTypeInRange(
	samples: CursorTelemetryPoint[],
	startMs: number,
	endMs: number,
	cursorType: NonNullable<CursorTelemetryPoint["cursorType"]>,
): void {
	for (const sample of samples) {
		if (sample.timeMs < startMs || sample.timeMs > endMs) continue;
		if (!sample.cursorType) sample.cursorType = cursorType;
	}
}

/** Sort, clamp and infer cursor types from detected interactions and drags. */
export function normalizeCursorTelemetry(
	telemetry: CursorTelemetryPoint[],
	totalMs: number,
): CursorTelemetryPoint[] {
	const normalized = [...telemetry]
		.filter(
			(sample) =>
				Number.isFinite(sample.timeMs) &&
				Number.isFinite(sample.cx) &&
				Number.isFinite(sample.cy),
		)
		.sort((a, b) => a.timeMs - b.timeMs)
		.map((sample) => normalizeTelemetrySample(sample, totalMs));

	for (const candidate of detectInteractionCandidates(normalized)) {
		if (candidate.kind === "text-selection") {
			applyCursorTypeInRange(
				normalized,
				candidate.centerTimeMs - 140,
				candidate.centerTimeMs + 1200,
				"text",
			);
		} else if (
			candidate.kind === "text-field-click" ||
			candidate.kind === "text-focus-like"
		) {
			applyCursorTypeInRange(
				normalized,
				candidate.centerTimeMs - 100,
				candidate.centerTimeMs + 900,
				"text",
			);
		}
	}

	for (const sample of normalized) {
		if (
			sample.interactionType !== "click" &&
			sample.interactionType !== "double-click"
		)
			continue;
		const mouseUp = normalized.find(
			(candidate) =>
				candidate.timeMs > sample.timeMs &&
				candidate.interactionType === "mouseup",
		);
		if (!mouseUp) continue;
		const dragDuration = mouseUp.timeMs - sample.timeMs;
		const dragDistance = Math.hypot(
			mouseUp.cx - sample.cx,
			mouseUp.cy - sample.cy,
		);
		if (dragDuration >= 160 && dragDistance > 0.015) {
			const isTextDrag =
				Math.abs(mouseUp.cx - sample.cx) >
				Math.abs(mouseUp.cy - sample.cy) * 1.8;
			applyCursorTypeInRange(
				normalized,
				sample.timeMs,
				mouseUp.timeMs,
				isTextDrag ? "text" : "closed-hand",
			);
		}
	}

	return normalized;
}

/** Runs of near-stationary samples between 450ms and 2600ms long. */
export function detectZoomDwellCandidates(
	samples: CursorTelemetryPoint[],
): ZoomDwellCandidate[] {
	if (samples.length < 2) return [];
	const dwellCandidates: ZoomDwellCandidate[] = [];
	let runStart = 0;

	const pushRunIfDwell = (startIndex: number, endIndexExclusive: number) => {
		if (endIndexExclusive - startIndex < 2) return;
		const start = samples[startIndex];
		const end = samples[endIndexExclusive - 1];
		const runDuration = end.timeMs - start.timeMs;
		if (
			runDuration < MIN_DWELL_DURATION_MS ||
			runDuration > MAX_DWELL_DURATION_MS
		)
			return;
		const run = samples.slice(startIndex, endIndexExclusive);
		const avgCx = run.reduce((sum, sample) => sum + sample.cx, 0) / run.length;
		const avgCy = run.reduce((sum, sample) => sum + sample.cy, 0) / run.length;
		dwellCandidates.push({
			centerTimeMs: Math.round((start.timeMs + end.timeMs) / 2),
			focus: { cx: avgCx, cy: avgCy },
			strength: runDuration,
		});
	};

	for (let index = 1; index < samples.length; index += 1) {
		const prev = samples[index - 1];
		const curr = samples[index];
		if (
			Math.hypot(curr.cx - prev.cx, curr.cy - prev.cy) > DWELL_MOVE_THRESHOLD
		) {
			pushRunIfDwell(runStart, index);
			runStart = index;
		}
	}
	pushRunIfDwell(runStart, samples.length);
	return dwellCandidates;
}

/** Explicit clicks, dwell heuristics and synthetic double-click pairs. */
export function detectInteractionCandidates(
	samples: CursorTelemetryPoint[],
): CursorInteractionCandidate[] {
	const explicit: CursorInteractionCandidate[] = samples
		.filter((sample) => isExplicitClickType(sample.interactionType))
		.map((clickSample) => {
			const kind = classifyPostClickBehavior(samples, clickSample);
			const baseStrength =
				kind === "double-click-like"
					? 1500
					: kind === "dropdown-open"
						? 1200
						: kind === "text-selection"
							? 1300
							: kind === "text-field-click"
								? 1100
								: 900;
			return {
				centerTimeMs: Math.round(clickSample.timeMs),
				focus: { cx: clickSample.cx, cy: clickSample.cy },
				strength: baseStrength,
				kind,
				source: "explicit" as const,
			};
		});

	const dwell = detectZoomDwellCandidates(
		samples,
	).map<CursorInteractionCandidate>((candidate) => {
		if (candidate.strength >= 1100)
			return { ...candidate, kind: "text-focus-like", source: "heuristic" };
		if (candidate.strength <= 800)
			return { ...candidate, kind: "click-like", source: "heuristic" };
		return { ...candidate, kind: "dwell", source: "heuristic" };
	});

	const doubleClicks: CursorInteractionCandidate[] = [];
	const sorted = [...dwell].sort((a, b) => a.centerTimeMs - b.centerTimeMs);
	for (let index = 1; index < sorted.length; index += 1) {
		const prev = sorted[index - 1];
		const curr = sorted[index];
		const timeGap = curr.centerTimeMs - prev.centerTimeMs;
		const spatialGap = Math.hypot(
			curr.focus.cx - prev.focus.cx,
			curr.focus.cy - prev.focus.cy,
		);
		const bothShort = prev.strength <= 900 && curr.strength <= 900;
		if (bothShort && timeGap <= 450 && spatialGap <= 0.035) {
			doubleClicks.push({
				centerTimeMs: Math.round((prev.centerTimeMs + curr.centerTimeMs) / 2),
				focus: {
					cx: (prev.focus.cx + curr.focus.cx) / 2,
					cy: (prev.focus.cy + curr.focus.cy) / 2,
				},
				strength: prev.strength + curr.strength + 500,
				kind: "double-click-like",
				source: "heuristic",
			});
		}
	}

	return [...explicit, ...dwell, ...doubleClicks];
}

/** Classify what the user did after clicking, from the post-click trajectory. */
export function classifyPostClickBehavior(
	samples: CursorTelemetryPoint[],
	clickSample: CursorTelemetryPoint,
): InteractionKind {
	if (clickSample.interactionType === "double-click")
		return "double-click-like";

	const clickTime = clickSample.timeMs;
	const mouseUpAfter = samples.find(
		(sample) =>
			sample.interactionType === "mouseup" &&
			sample.timeMs > clickTime &&
			sample.timeMs - clickTime < 3000,
	);
	if (mouseUpAfter) {
		const dragDx = Math.abs(mouseUpAfter.cx - clickSample.cx);
		const dragDy = Math.abs(mouseUpAfter.cy - clickSample.cy);
		const dragDuration = mouseUpAfter.timeMs - clickTime;
		if (dragDuration >= 200 && dragDx > 0.03 && dragDx > dragDy * 1.8)
			return "text-selection";
	}

	const moveSamples = samples.filter(
		(sample) =>
			sample.timeMs > clickTime + 100 &&
			sample.timeMs <= clickTime + 2000 &&
			(sample.interactionType === "move" || !sample.interactionType),
	);
	if (moveSamples.length < 3) return "text-field-click";

	let maxDist = 0;
	let totalAbsDx = 0;
	let totalAbsDy = 0;
	for (const sample of moveSamples) {
		maxDist = Math.max(
			maxDist,
			Math.hypot(sample.cx - clickSample.cx, sample.cy - clickSample.cy),
		);
		totalAbsDx += Math.abs(sample.cx - clickSample.cx);
		totalAbsDy += Math.abs(sample.cy - clickSample.cy);
	}
	if (maxDist < 0.02) return "text-field-click";

	const netDy = moveSamples[moveSamples.length - 1].cy - clickSample.cy;
	if (netDy > 0.03 && totalAbsDy > totalAbsDx * 1.5) return "dropdown-open";
	if (totalAbsDx > 0.03 && totalAbsDx > totalAbsDy * 1.8)
		return "text-selection";
	return "click-like";
}
