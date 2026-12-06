/**
 * Caption cues → Octavius timeline carriers.
 *
 * Cues are canonical in `details.recordly.captions.cues`. IMPORTANT (CP-5):
 * no production path renders Recordly caption pixels today — the Rust
 * `RecordlyClipData` does not model captions, the TS preview has no overlay
 * caller for `buildActiveCaptionLayout`, and the carriers built here are
 * transparent by design. Cues/styling are therefore preserved project data
 * plus .srt/.vtt sidecar output only; nothing may claim they are visible
 * in preview or export until an overlay renderer ships.
 * `RECORDLY_CAPTION_OVERLAY_RENDERED` below is the single flag for that
 * fact — flip it only together with the renderer that paints the cues.
 * A carrier clip exists so a cue can be selected, moved and trimmed with
 * the normal timeline tools; it paints nothing itself. Cue spans are
 * clip-local, so the carrier's position is the owning recording clip's
 * start plus that span.
 */

import type { Clip } from "../engine/engine-core";
import type { CaptionCue } from "./types";

/**
 * False until a production preview/export path actually paints Recordly
 * caption cues (CP-5). UI copy must read this rather than implying
 * visibility.
 */
export const RECORDLY_CAPTION_OVERLAY_RENDERED = false;

export const CAPTION_CARRIER_TYPE = "shape" as const;
export const CAPTION_CARRIER_DETAILS_KEY = "recordlyCaptionId";
/** Lane name used when a recording has no dedicated caption track yet. */
export const CAPTION_TRACK_NAME = "Captions";
/** Default cue length used by "Add cue" and timeline quick-add. */
export const DEFAULT_CUE_LENGTH_MS = 2400;

export interface CaptionClipContext {
	trackId: string;
	/** Absolute project time where the owning recording clip starts. */
	clipStartMs: number;
}

/**
 * A cue's timeline span for a playhead position. The playhead is absolute while
 * cues are clip-local, and the result is clamped so a playhead outside the clip
 * still produces a valid 1 ms-or-longer cue.
 */
export function cueAtPlayhead(
	playheadMs: number,
	clipStartMs: number,
	durationMs: number,
	lengthMs = DEFAULT_CUE_LENGTH_MS,
): { startMs: number; endMs: number } {
	const duration = Math.max(1, Math.round(durationMs));
	const length = Math.max(1, Math.round(lengthMs));
	const local = Math.round(playheadMs - clipStartMs);
	const startMs = Math.min(Math.max(0, local), duration - 1);
	return { startMs, endMs: Math.min(duration, startMs + length) };
}

/** First line of the cue, shortened for the timeline strip. */
export function captionLabel(cue: CaptionCue): string {
	const line = cue.text.split(/\r?\n/)[0]?.trim() ?? "";
	if (!line) return "Caption";
	return line.length > 40 ? `${line.slice(0, 37)}...` : line;
}

/** Build a transparent timeline carrier for one cue. */
export function captionToClip(cue: CaptionCue, ctx: CaptionClipContext): Clip {
	const start = Math.round(ctx.clipStartMs + cue.startMs);
	const end = Math.max(start + 1, Math.round(ctx.clipStartMs + cue.endMs));
	return {
		id: cue.id,
		trackId: ctx.trackId,
		type: CAPTION_CARRIER_TYPE,
		name: captionLabel(cue),
		display: { from: start, to: end },
		trim: { from: 0, to: end - start },
		transform: {
			x: 0,
			y: 0,
			scaleX: 1,
			scaleY: 1,
			rotate: 0,
			opacity: 1,
			flipX: false,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
		},
		details: {
			// Fully transparent fill keeps the carrier invisible in every renderer.
			backgroundColor: "#00000000",
			shapeFill: "#00000000",
			[CAPTION_CARRIER_DETAILS_KEY]: cue.id,
			recordlyCarrier: true,
		},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	};
}

export interface CaptionReconcilePlan {
	add: Clip[];
	update: Clip[];
	remove: string[];
}

/**
 * Reconcile carriers against the canonical cue list. Carriers whose cue
 * disappeared are removed; changed cues update the existing carrier in place so
 * selection and stacking survive edits. Running it twice emits the same plan
 * the second time as the first (the update list becomes empty).
 */
export function reconcileCaptionCarriers(
	cues: readonly CaptionCue[],
	existingClips: readonly Clip[],
	ctx: CaptionClipContext,
): CaptionReconcilePlan {
	const byId = new Map<string, Clip>();
	for (const clip of existingClips) {
		const id = clip.details?.[CAPTION_CARRIER_DETAILS_KEY];
		if (typeof id === "string") byId.set(id, clip);
	}

	const plan: CaptionReconcilePlan = { add: [], update: [], remove: [] };
	const seen = new Set<string>();

	for (const cue of cues) {
		seen.add(cue.id);
		const desired = captionToClip(cue, ctx);
		const existing = byId.get(cue.id);
		if (!existing) {
			plan.add.push(desired);
			continue;
		}
		const timeChanged =
			existing.display.from !== desired.display.from ||
			existing.display.to !== desired.display.to;
		if (
			timeChanged ||
			existing.trackId !== desired.trackId ||
			existing.name !== desired.name
		) {
			plan.update.push({
				...existing,
				name: desired.name,
				trackId: desired.trackId,
				display: desired.display,
				trim: desired.trim,
			});
		}
	}

	for (const [id, clip] of byId) {
		if (!seen.has(id)) plan.remove.push(clip.id);
	}

	return plan;
}
