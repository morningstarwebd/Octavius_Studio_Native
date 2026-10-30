/**
 * Annotation regions → Octavius timeline carriers.
 *
 * Annotations are authored in `details.recordly.annotations` (canonical) and
 * mirrored onto a real timeline clip so they can be selected, moved and trimmed
 * with the normal editor tools. The carrier clip renders nothing itself; the
 * screen-recording overlay pass draws the annotation, so there is exactly one
 * renderer for annotation visuals.
 */

import type { Clip } from "../engine/engine-core";
import { nanoid } from "../engine/engine-core";
import { DEFAULT_ANNOTATION_SIZE, DEFAULT_ANNOTATION_STYLE } from "./defaults";
import type { AnnotationRegion } from "./types";

export const ANNOTATION_CARRIER_TYPE = "shape" as const;
export const ANNOTATION_CARRIER_DETAILS_KEY = "recordlyAnnotationId";

export interface AnnotationClipContext {
	trackId: string;
	/**
	 * Row → carrier track. Row 0 is the top video track; higher rows are the
	 * dedicated "Annotations n" lanes the panel creates on demand. Falls back to
	 * `trackId` so a caller without rows keeps the single-lane behaviour.
	 */
	resolveTrackId?: (trackIndex: number) => string;
	canvasWidth: number;
	canvasHeight: number;
	/**
	 * Absolute project time where the owning recording clip starts. Annotation
	 * spans are clip-local (the same clock the preview overlay samples), so the
	 * carrier's timeline position is this offset plus the local span.
	 */
	clipStartMs: number;
	name?: string;
}

/**
 * Reference behaviour: a new annotation gets its own row, so two annotations
 * that overlap in time never share a lane.
 */
export function nextAnnotationTrackIndex(
	annotations: readonly AnnotationRegion[],
): number {
	return annotations.reduce(
		(max, annotation) => Math.max(max, annotation.trackIndex ?? 0),
		-1,
	) + 1;
}

/** Stable lane name for row > 0; row 0 stays on the footage's video track. */
export function annotationRowTrackName(trackIndex: number): string {
	return `Annotations ${Math.max(0, Math.floor(trackIndex)) + 1}`;
}

function clamp(value: number, min: number, max: number): number {
	return Math.min(max, Math.max(min, value));
}

/** Region position is a 0..100 percentage of the canvas, top-left anchored. */
export function annotationToTransform(
	annotation: AnnotationRegion,
	canvasWidth: number,
	canvasHeight: number,
): { x: number; y: number } {
	const size = annotation.size ?? DEFAULT_ANNOTATION_SIZE;
	const centerXPercent = annotation.position.x + size.width / 2;
	const centerYPercent = annotation.position.y + size.height / 2;
	return {
		x: ((centerXPercent - 50) / 100) * canvasWidth,
		y: ((centerYPercent - 50) / 100) * canvasHeight,
	};
}

export function annotationLabel(annotation: AnnotationRegion): string {
	switch (annotation.type) {
		case "text":
			return annotation.textContent || annotation.content || "Text";
		case "image":
			return "Image annotation";
		case "figure":
			return "Arrow";
		case "blur":
			return "Blur";
		default:
			return "Annotation";
	}
}

/** Build a timeline carrier clip for one annotation region. */
export function annotationToClip(
	annotation: AnnotationRegion,
	ctx: AnnotationClipContext,
): Clip {
	const { x, y } = annotationToTransform(
		annotation,
		ctx.canvasWidth,
		ctx.canvasHeight,
	);
	const start = Math.round(ctx.clipStartMs + annotation.startMs);
	const end = Math.max(start + 1, Math.round(ctx.clipStartMs + annotation.endMs));
	const trackId =
		ctx.resolveTrackId?.(annotation.trackIndex ?? 0) ?? ctx.trackId;
	return {
		id: annotation.id,
		trackId,
		type: ANNOTATION_CARRIER_TYPE,
		name: ctx.name ?? annotationLabel(annotation),
		display: { from: start, to: end },
		trim: { from: 0, to: end - start },
		transform: {
			x,
			y,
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
			[ANNOTATION_CARRIER_DETAILS_KEY]: annotation.id,
			recordlyCarrier: true,
		},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	};
}

/** Fold timeline edits (time span) from a carrier back into the region. */
export function carrierClipToAnnotation(
	clip: Clip,
	annotation: AnnotationRegion,
	clipStartMs = 0,
): AnnotationRegion {
	const localFrom = clip.display.from - clipStartMs;
	const localTo = clip.display.to - clipStartMs;
	return {
		...annotation,
		startMs: Math.round(localFrom),
		endMs: Math.max(Math.round(localFrom) + 1, Math.round(localTo)),
	};
}

/**
 * Position mapping needs the canvas size, so it is a separate helper rather
 * than being smuggled through the clip. Kept explicit for testability.
 */
export function carrierClipPositionToAnnotation(
	clip: Clip,
	annotation: AnnotationRegion,
	canvasWidth: number,
	canvasHeight: number,
	clipStartMs = 0,
): AnnotationRegion {
	const size = annotation.size ?? DEFAULT_ANNOTATION_SIZE;
	const centerXPercent =
		(clip.transform.x / Math.max(1, canvasWidth)) * 100 + 50;
	const centerYPercent =
		(clip.transform.y / Math.max(1, canvasHeight)) * 100 + 50;
	return {
		...carrierClipToAnnotation(clip, annotation, clipStartMs),
		position: {
			x: clamp(centerXPercent - size.width / 2, 0, 100),
			y: clamp(centerYPercent - size.height / 2, 0, 100),
		},
	};
}

export interface AnnotationReconcilePlan {
	add: Clip[];
	update: Clip[];
	remove: string[];
}

/**
 * Reconcile carrier clips against the canonical region list. Clips whose region
 * disappeared are removed; region changes update the existing carrier in place
 * so selection and stacking survive edits.
 */
export function reconcileAnnotationCarriers(
	annotations: AnnotationRegion[],
	existingClips: Clip[],
	ctx: AnnotationClipContext,
): AnnotationReconcilePlan {
	const byId = new Map<string, Clip>();
	for (const clip of existingClips) {
		const id = clip.details?.[ANNOTATION_CARRIER_DETAILS_KEY];
		if (typeof id === "string") byId.set(id, clip);
	}

	const plan: AnnotationReconcilePlan = { add: [], update: [], remove: [] };
	const seen = new Set<string>();

	for (const annotation of annotations) {
		seen.add(annotation.id);
		const desired = annotationToClip(annotation, ctx);
		const existing = byId.get(annotation.id);
		if (!existing) {
			plan.add.push(desired);
			continue;
		}
		const timeChanged =
			existing.display.from !== desired.display.from ||
			existing.display.to !== desired.display.to;
		const positionChanged =
			Math.abs(existing.transform.x - desired.transform.x) > 0.5 ||
			Math.abs(existing.transform.y - desired.transform.y) > 0.5;
		const trackChanged = existing.trackId !== ctx.trackId;
		if (
			timeChanged ||
			positionChanged ||
			trackChanged ||
			existing.name !== desired.name
		) {
			plan.update.push({
				...existing,
				name: desired.name,
				trackId: desired.trackId,
				display: desired.display,
				trim: desired.trim,
				transform: {
					...existing.transform,
					x: desired.transform.x,
					y: desired.transform.y,
				},
			});
		}
	}

	for (const [id, clip] of byId) {
		if (!seen.has(id)) plan.remove.push(clip.id);
	}

	return plan;
}

/** New annotation region with Recordly-compatible defaults. */
export function createAnnotationRegion(params: {
	startMs: number;
	endMs: number;
	type?: AnnotationRegion["type"];
	zIndex: number;
	trackIndex?: number;
}): AnnotationRegion {
	const start = Math.round(params.startMs);
	const end = Math.max(start + 1, Math.round(params.endMs));
	const type = params.type ?? "text";
	return {
		id: `annotation-${nanoid()}`,
		startMs: start,
		endMs: end,
		type,
		content: type === "text" ? "Enter text..." : "",
		textContent: type === "text" ? "Enter text..." : undefined,
		position: { x: 50, y: 50 },
		size: { ...DEFAULT_ANNOTATION_SIZE },
		style: { ...DEFAULT_ANNOTATION_STYLE },
		zIndex: params.zIndex,
		trackIndex: params.trackIndex,
		...(type === "figure"
			? {
					figureData: {
						arrowDirection: "right" as const,
						color: "#2563EB",
						strokeWidth: 4,
					},
				}
			: {}),
		...(type === "blur" ? { blurIntensity: 20 } : {}),
	};
}
