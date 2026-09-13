/**
 * filter-active-clips.ts
 *
 * Pure functions for the player composition. Extracted so the per-frame
 * filter and transition overlap math can be unit-tested in isolation
 * (see tests/filter-active-clips.test.ts).
 *
 * Uses the canonical TransitionOverlap model — one implementation,
 * no duplicate overlap math.
 */

import { computeTransitionOverlap } from "../engine/transition-overlap";
import { dbg } from "../utils/debug-logger";

/**
 * Epsilon tolerance in ms to prevent black frames from floating-point precision
 * gaps between adjacent clips. When clip A ends at 1000.0ms and clip B starts
 * at 1000.0ms, floating-point arithmetic can produce tiny gaps that cause
 * no clip to be active for a frame.
 */
const BOUNDARY_EPSILON_MS = 0.5;

export interface MinimalClip {
	id: string;
	display: { from: number; to: number };
	trim?: { from: number; to: number };
	details?: Record<string, unknown>;
}

export interface MinimalTransition {
	outgoingClipId: string;
	incomingClipId: string | null;
	alignment: "center" | "start" | "end";
	durationMs: number;
	/** Optional — edge transitions (IN/OUT) use the clip's own boundaries. */
	placement?: "IN" | "OUT" | "BETWEEN";
}

/**
 * State owned by a single filter instance. Created via createClipFilter().
 * Each caller (composition, bake engine) gets its own instance so the
 * "ACTIVE CLIPS CHANGED" detection does not leak across callers.
 */
export interface ClipFilterState {
	_prevActiveIds: Set<string>;
	_prevTimeMs: number;
}

/**
 * Create an independent clip filter instance with its own state.
 * Use this in production code so each caller tracks changes independently.
 */
export function createClipFilter(): ClipFilterState {
	return { _prevActiveIds: new Set(), _prevTimeMs: -1 };
}

/**
 * Core filter logic — pure function with explicit state.
 * A clip is visible when timeMs is in [display.from, display.to),
 * or when the clip is involved in an active transition overlap window.
 *
 * Uses the canonical computeTransitionOverlap — one source of truth.
 */
/**
 * Bug B (live-path boundary hold): at a plain cut with no WebGL transition,
 * the outgoing clip's <Sequence> ends exclusively at the cut frame, so its
 * <video> unmounts exactly then while the incoming clip's <video> is still
 * seeking → a few black frames. To cover that gap we keep the outgoing clip
 * "active" for `boundaryHoldMs` past its logical end. The caller decides
 * which clips qualify (outgoing at a plain cut, not part of a WebGL transition)
 * via `boundaryHoldClipIds`; the actual last-frame paint is handled by the
 * clip's <Sequence> duration extension (see base-sequence.tsx).
 */
export interface ClipFilterOptions {
	boundaryHoldMs?: number;
	boundaryHoldClipIds?: Set<string>;
}

export function filterActiveClipsWithState<T extends MinimalClip>(
	clips: T[],
	transitions: MinimalTransition[],
	timeMs: number,
	state: ClipFilterState,
	options?: ClipFilterOptions,
): T[] {
	const byId = new Map<string, MinimalClip>();
	for (const c of clips) byId.set(c.id, c);

	const boundaryHoldMs = options?.boundaryHoldMs ?? 0;
	const boundaryHoldClipIds = options?.boundaryHoldClipIds;

	const result = clips.filter((clip) => {
		const holdExtend = boundaryHoldClipIds?.has(clip.id) ? boundaryHoldMs : 0;
		if (clip.display.from - BOUNDARY_EPSILON_MS <= timeMs && clip.display.to + holdExtend + BOUNDARY_EPSILON_MS > timeMs) return true;
		for (const t of transitions) {
			if (t.outgoingClipId !== clip.id && t.incomingClipId !== clip.id)
				continue;
			const outgoing = byId.get(t.outgoingClipId);
			if (!outgoing) continue;

			// Edge transitions (IN/OUT): extend the clip's own visibility window.
			// No second clip is required — the clip fades in from / out to black.
			const placement = t.placement ?? (t.incomingClipId ? "BETWEEN" : "OUT");
			if (placement === "IN" || placement === "OUT") {
				const start = placement === "IN"
					? outgoing.display.from
					: outgoing.display.to - t.durationMs;
				const end = placement === "IN"
					? outgoing.display.from + t.durationMs
					: outgoing.display.to;
				if (timeMs >= start - BOUNDARY_EPSILON_MS && timeMs <= end + BOUNDARY_EPSILON_MS) return true;
				continue;
			}

			const incoming = t.incomingClipId ? byId.get(t.incomingClipId) : null;
			if (!incoming) continue;
			const overlap = computeTransitionOverlap(
				t.alignment,
				t.durationMs,
				outgoing.display.to,
				{
					display: outgoing.display,
					trim: outgoing.trim ?? { from: 0, to: 0 },
					details: outgoing.details ?? {},
				},
				{
					display: incoming.display,
					trim: incoming.trim ?? { from: 0, to: 0 },
					details: incoming.details ?? {},
				},
			);
			if (timeMs >= overlap.presentationWindow.start && timeMs <= overlap.presentationWindow.end) return true;
		}
		return false;
	});

	const newActiveIds = new Set(result.map((c) => c.id));
	const added = result.filter((c) => !state._prevActiveIds.has(c.id));
	const removed = clips.filter(
		(c) => state._prevActiveIds.has(c.id) && !newActiveIds.has(c.id),
	);

	if (added.length > 0 || removed.length > 0) {
		dbg("filter", `ACTIVE CLIPS CHANGED`, {
			timeMs: timeMs.toFixed(1),
			added: added.map((c) => ({
				id: c.id,
				displayFrom: c.display.from,
				displayTo: c.display.to,
			})),
			removed: removed.map((c) => ({
				id: c.id,
				displayFrom: c.display.from,
				displayTo: c.display.to,
				reason: timeMs >= c.display.to ? "PAST_DISPLAY_TO" : "OUTSIDE_TRANSITION",
			})),
			activeCount: result.length,
			totalClips: clips.length,
		});

		for (const r of removed) {
			const isNearBoundary =
				Math.abs(timeMs - r.display.to) < 50 ||
				Math.abs(timeMs - r.display.from) < 50;
			if (isNearBoundary) {
				dbg("filter", `*** TEXT/CLIP BOUNDARY CROSSING — potential playhead stick ***`, {
					clipId: r.id,
					timeMs: timeMs.toFixed(1),
					displayTo: r.display.to,
					displayFrom: r.display.from,
					delta: (timeMs - r.display.to).toFixed(1),
				});
			}
		}
	}

	if (result.length === 0 && clips.length > 0) {
		dbg("filter", `*** NO ACTIVE CLIPS AT THIS TIME — BLACK SCREEN ***`, {
			timeMs: timeMs.toFixed(1),
			totalClips: clips.length,
			clipRanges: clips.map(c => ({
				id: c.id,
				from: c.display.from,
				to: c.display.to,
			})),
			transitions: transitions.map(t => ({
				outgoing: t.outgoingClipId,
				incoming: t.incomingClipId,
				alignment: t.alignment,
				durationMs: t.durationMs,
			})),
		});
	}

	state._prevActiveIds = newActiveIds;
	state._prevTimeMs = timeMs;

	return result;
}

/**
 * Convenience wrapper that creates a fresh state on every call.
 * Use createClipFilter() + filterActiveClipsWithState() in production
 * for proper state isolation.
 */
export const filterActiveClips = <T extends MinimalClip>(
	clips: T[],
	transitions: MinimalTransition[],
	timeMs: number,
): T[] => {
	return filterActiveClipsWithState(clips, transitions, timeMs, {
		_prevActiveIds: new Set(),
		_prevTimeMs: -1,
	});
};
