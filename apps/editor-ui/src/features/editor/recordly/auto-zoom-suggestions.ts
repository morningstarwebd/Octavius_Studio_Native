/**
 * Suggestion-assembly half of the auto-zoom engine, split out of
 * `auto-zoom.ts`: click clustering and reserved-span filtering into the
 * suggested zoom windows the UI accepts.
 */

import {
	type CursorInteractionCandidate,
	detectInteractionCandidates,
	isExplicitClickType,
	normalizeCursorTelemetry,
} from "./auto-zoom-detection";
import type { CursorTelemetryPoint, ZoomFocus } from "./types";

export const CLICK_CLUSTER_MERGE_GAP_MS = 2500;
export const CLICK_CLUSTER_PAD_MS = 500;

export interface SuggestedZoomRegion {
	start: number;
	end: number;
	focus: ZoomFocus;
}

export type InteractionZoomSuggestionStatus =
	| "ok"
	| "no-telemetry"
	| "no-interactions"
	| "no-slots";

export interface InteractionZoomSuggestionResult {
	status: InteractionZoomSuggestionStatus;
	suggestions: SuggestedZoomRegion[];
}

/** Group clicks whose consecutive gap is at most `mergeGapMs`. */
export function buildClickClusters(
	clicks: CursorInteractionCandidate[],
	mergeGapMs: number,
): Array<{ firstMs: number; lastMs: number; focus: ZoomFocus }> {
	if (clicks.length === 0) return [];
	const sorted = [...clicks].sort((a, b) => a.centerTimeMs - b.centerTimeMs);
	const clusters: Array<{ firstMs: number; lastMs: number; focus: ZoomFocus }> =
		[];

	let clusterStart = sorted[0].centerTimeMs;
	let clusterEnd = sorted[0].centerTimeMs;
	let bestStrength = sorted[0].strength;
	let bestFocus = sorted[0].focus;

	for (let index = 1; index < sorted.length; index += 1) {
		const click = sorted[index];
		if (click.centerTimeMs - clusterEnd <= mergeGapMs) {
			clusterEnd = Math.max(clusterEnd, click.centerTimeMs);
			if (click.strength > bestStrength) {
				bestStrength = click.strength;
				bestFocus = click.focus;
			}
		} else {
			clusters.push({
				firstMs: clusterStart,
				lastMs: clusterEnd,
				focus: bestFocus,
			});
			clusterStart = click.centerTimeMs;
			clusterEnd = click.centerTimeMs;
			bestStrength = click.strength;
			bestFocus = click.focus;
		}
	}
	clusters.push({
		firstMs: clusterStart,
		lastMs: clusterEnd,
		focus: bestFocus,
	});
	return clusters;
}

/**
 * Derive zoom windows from explicit clicks only; dwell heuristics are used for
 * cursor-shape inference, not for placing zooms.
 */
export function buildInteractionZoomSuggestions(params: {
	cursorTelemetry: CursorTelemetryPoint[];
	totalMs: number;
	defaultDurationMs: number;
	reservedSpans?: Array<{ start: number; end: number }>;
	/** Accepted for API parity with the reference; not used by the algorithm. */
	spacingMs?: number;
	mergeGapMs?: number;
	padMs?: number;
}): InteractionZoomSuggestionResult {
	const {
		cursorTelemetry,
		totalMs,
		reservedSpans = [],
		mergeGapMs = CLICK_CLUSTER_MERGE_GAP_MS,
		padMs = CLICK_CLUSTER_PAD_MS,
	} = params;

	if (totalMs <= 0) return { status: "no-slots", suggestions: [] };

	const normalized = normalizeCursorTelemetry(cursorTelemetry, totalMs);
	if (normalized.length === 0)
		return { status: "no-telemetry", suggestions: [] };
	if (
		normalized.length === 1 &&
		!isExplicitClickType(normalized[0].interactionType)
	) {
		return { status: "no-telemetry", suggestions: [] };
	}

	const clicks = detectInteractionCandidates(normalized).filter(
		(candidate) => candidate.source === "explicit",
	);
	if (clicks.length === 0)
		return { status: "no-interactions", suggestions: [] };

	const clusters = buildClickClusters(clicks, mergeGapMs);
	const reserved = [...reservedSpans].sort((a, b) => a.start - b.start);
	const suggestions: SuggestedZoomRegion[] = [];

	for (const cluster of clusters) {
		const regionStart = Math.max(0, cluster.firstMs - padMs);
		const regionEnd = Math.min(totalMs, cluster.lastMs + padMs);
		if (regionEnd <= regionStart) continue;
		if (
			reserved.some((span) => regionEnd > span.start && regionStart < span.end)
		)
			continue;
		reserved.push({ start: regionStart, end: regionEnd });
		suggestions.push({
			start: regionStart,
			end: regionEnd,
			focus: cluster.focus,
		});
	}

	if (suggestions.length === 0) return { status: "no-slots", suggestions: [] };
	suggestions.sort((a, b) => a.start - b.start);
	return { status: "ok", suggestions };
}
