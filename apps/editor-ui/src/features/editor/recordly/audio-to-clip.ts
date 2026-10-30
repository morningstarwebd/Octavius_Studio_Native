/**
 * Audio regions → Octavius audio clips.
 *
 * Recordly models imported audio as timeline regions with their own volume and
 * optional normalisation. Octavius already has first-class audio clips, so each
 * region becomes one clip carrying the region id for round-tripping.
 */

import type { Clip } from "../engine/engine-core";
import { nanoid } from "../engine/engine-core";
import type { AudioRegion } from "./types";

export const AUDIO_REGION_DETAILS_KEY = "recordlyAudioRegionId";

export interface AudioClipContext {
	trackId: string;
	name?: string;
}

export function audioRegionToClip(
	region: AudioRegion,
	ctx: AudioClipContext,
): Clip {
	const start = Math.round(region.startMs);
	const end = Math.max(start + 1, Math.round(region.endMs));
	return {
		id: region.id,
		trackId: ctx.trackId,
		type: "audio",
		name: ctx.name ?? `Audio ${region.id.slice(-4)}`,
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
			src: region.audioPath,
			// Octavius stores volume as 0..100 UI units on audio clips.
			volume: Math.round(region.volume * 100),
			audioSourceType: "imported",
			normalize: region.normalize === true,
			[AUDIO_REGION_DETAILS_KEY]: region.id,
		},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	};
}

export function clipToAudioRegion(
	clip: Clip,
	region: AudioRegion,
): AudioRegion {
	const volume =
		typeof clip.details.volume === "number"
			? clip.details.volume / 100
			: region.volume;
	return {
		...region,
		startMs: Math.round(clip.display.from),
		endMs: Math.max(
			Math.round(clip.display.from) + 1,
			Math.round(clip.display.to),
		),
		volume: Math.min(2, Math.max(0, volume)),
		...(typeof clip.details.src === "string"
			? { audioPath: clip.details.src }
			: {}),
		...(typeof clip.details.normalize === "boolean"
			? { normalize: clip.details.normalize }
			: {}),
	};
}

export function createAudioRegion(params: {
	startMs: number;
	endMs: number;
	audioPath: string;
	volume?: number;
	normalize?: boolean;
	trackIndex?: number;
}): AudioRegion {
	const start = Math.round(params.startMs);
	return {
		id: `audio-${nanoid()}`,
		startMs: start,
		endMs: Math.max(start + 1, Math.round(params.endMs)),
		audioPath: params.audioPath,
		volume: params.volume ?? 1,
		normalize: params.normalize ?? false,
		trackIndex: params.trackIndex,
	};
}

export interface AudioReconcilePlan {
	add: Clip[];
	update: Clip[];
	remove: string[];
}

/** Reconcile audio clips against the canonical region list. */
export function reconcileAudioRegions(
	regions: AudioRegion[],
	existingClips: Clip[],
	ctx: AudioClipContext,
): AudioReconcilePlan {
	const byId = new Map<string, Clip>();
	for (const clip of existingClips) {
		const id = clip.details?.[AUDIO_REGION_DETAILS_KEY];
		if (typeof id === "string") byId.set(id, clip);
	}

	const plan: AudioReconcilePlan = { add: [], update: [], remove: [] };
	const seen = new Set<string>();

	for (const region of regions) {
		seen.add(region.id);
		const desired = audioRegionToClip(region, ctx);
		const existing = byId.get(region.id);
		if (!existing) {
			plan.add.push(desired);
			continue;
		}
		const changed =
			existing.display.from !== desired.display.from ||
			existing.display.to !== desired.display.to ||
			existing.details.volume !== desired.details.volume ||
			existing.details.src !== desired.details.src ||
			existing.trackId !== desired.trackId;
		if (changed) {
			plan.update.push({
				...existing,
				trackId: desired.trackId,
				display: desired.display,
				trim: desired.trim,
				details: { ...existing.details, ...desired.details },
			});
		}
	}

	for (const [id, clip] of byId) {
		if (!seen.has(id)) plan.remove.push(clip.id);
	}

	return plan;
}
