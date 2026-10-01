import type { PendingCandidate } from "../runtime/pending-tasks";

/**
 * Structured timeline placement (locked plan 05.3).
 *
 * The contract is deliberately narrow: the AGENT normalises the user's
 * language into structured fields, and this module resolves those fields
 * deterministically. Nothing here parses English — if a phrase like "at the
 * end" reaches the executor it is rejected and the agent is asked, because a
 * guessed placement silently misplaces media.
 */
export type PlacementKind = "playhead" | "end" | "time";

export interface PlacementInput {
	targetTrackId?: string;
	placement?: PlacementKind;
	dropTimeMs?: number;
}

export interface TrackLike {
	id: string;
	kind: string;
}

/** End time per track id, used to resolve `placement: "end"`. */
export type TrackEnds = Record<string, number>;

export type PlacementResolution =
	| { targetTrackId: string; dropTimeMs: number }
	| {
			needsQuestion: true;
			kind: "selection" | "clarification";
			missing: string[];
			question: string;
			candidates?: PendingCandidate[];
	  };

function videoTracks(tracks: TrackLike[]): TrackLike[] {
	return tracks.filter((t) => t.kind === "video");
}

function trackLabel(track: TrackLike): string {
	// V1 → "V1", v-track-2 → "v-track-2"; used only for the question text.
	return track.id;
}

/**
 * Resolve a structured placement request into concrete coordinates, or return
 * a question when something genuinely cannot be determined.
 *
 * @param playheadMs live playhead, read at execute time
 * @param ends       per-track end time, read at execute time
 */
export function resolvePlacementInput(
	input: PlacementInput,
	tracks: TrackLike[],
	playheadMs: number,
	ends: TrackEnds,
): PlacementResolution {
	// ── Track ────────────────────────────────────────────────────────────
	let targetTrackId = input.targetTrackId;
	if (!targetTrackId) {
		const candidates = videoTracks(tracks);
		if (candidates.length === 1) {
			targetTrackId = candidates[0].id;
		} else {
			return {
				needsQuestion: true,
				kind: "selection",
				missing: ["targetTrackId"],
				question: `Which video track should I use? (${candidates
					.map(trackLabel)
					.join(", ")})`,
				candidates: candidates.map((t) => ({ id: t.id, name: t.id })),
			};
		}
	}
	if (!videoTracks(tracks).some((t) => t.id === targetTrackId)) {
		return {
			needsQuestion: true,
			kind: "selection",
			missing: ["targetTrackId"],
			question: `I could not find a video track called "${targetTrackId}". Which video track should I use? (${videoTracks(tracks)
				.map(trackLabel)
				.join(", ")})`,
			candidates: videoTracks(tracks).map((t) => ({ id: t.id, name: t.id })),
		};
	}

	// ── Placement ────────────────────────────────────────────────────────
	switch (input.placement) {
		case "time": {
			if (typeof input.dropTimeMs !== "number" || !Number.isFinite(input.dropTimeMs)) {
				return {
					needsQuestion: true,
					kind: "clarification",
					missing: ["dropTimeMs"],
					question: `What time should I place it on ${targetTrackId}? Give me a time (e.g. "10 seconds").`,
				};
			}
			return { targetTrackId, dropTimeMs: Math.max(0, input.dropTimeMs) };
		}
		case "playhead":
			return { targetTrackId, dropTimeMs: Math.max(0, playheadMs) };
		case "end": {
			const end = ends[targetTrackId];
			if (typeof end !== "number" || !Number.isFinite(end)) {
				// An empty track has no end yet — start at zero rather than guess.
				return { targetTrackId, dropTimeMs: 0 };
			}
			return { targetTrackId, dropTimeMs: Math.max(0, end) };
		}
		default:
			return {
				needsQuestion: true,
				kind: "clarification",
				missing: ["placement"],
				question: `Where on ${targetTrackId} should I place it — at the playhead, at the end, or at a specific time?`,
			};
	}
}

/**
 * Normalise loosely-typed tool arguments into the structured contract.
 *
 * Accepts a track NAME in `targetTrack` and drops any placement value that is
 * not one of the three legal kinds, so a stray English phrase can never be
 * executed as if it were a decision the agent had resolved.
 */
export function normalizePlacementArgs(
	raw: {
		targetTrackId?: string;
		targetTrack?: string;
		placement?: unknown;
		dropTimeMs?: number;
	},
	tracks: TrackLike[],
): PlacementInput {
	let targetTrackId = raw.targetTrackId;
	if (!targetTrackId && raw.targetTrack) {
		const wanted = raw.targetTrack.trim().toLowerCase();
		const hit = videoTracks(tracks).find(
			(t) => t.id.toLowerCase() === wanted,
		);
		if (hit) targetTrackId = hit.id;
	}
	const placement =
		raw.placement === "playhead" ||
		raw.placement === "end" ||
		raw.placement === "time"
			? raw.placement
			: undefined;
	const out: PlacementInput = {};
	if (targetTrackId) out.targetTrackId = targetTrackId;
	if (placement) out.placement = placement;
	if (typeof raw.dropTimeMs === "number" && Number.isFinite(raw.dropTimeMs))
		out.dropTimeMs = raw.dropTimeMs;
	return out;
}
