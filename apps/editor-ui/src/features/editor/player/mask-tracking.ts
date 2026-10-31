/**
 * player/mask-tracking.ts
 *
 * Render-time sampling of the native mask tracker's keyframe output.
 *
 * The tracker writes six ordinary numeric tracks per mask:
 *   mask.{maskId}.a | b | c | d | tx | ty
 * holding the seed→frame affine in ELEMENT-FRACTION space
 * (`x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`).
 *
 * This module samples those tracks for the DOM preview and maps the mask's
 * geometry (canvas pixels) with the same rules the Rust evaluator uses
 * (`clip_eval::masks::apply_tracked_affine`), so browser export / live DOM
 * preview and native preview / export agree.
 */

import type { Mask } from "../engine/engine-core";
import { sampleKeyframeTrack } from "../engine/keyframe-engine";
import { getKeyframesDirect } from "../store/use-keyframe-store";
import { MASK_TRACK_KEY_PREFIX } from "../render/export/types";

/** Canonical track-name prefix, shared with export canonicalization. */
export const MASK_TRACK_PREFIX = MASK_TRACK_KEY_PREFIX;

/** The six affine channels, in the order the tracker emits them. */
export const MASK_TRACK_SUFFIXES = ["a", "b", "c", "d", "tx", "ty"] as const;
export type MaskTrackSuffix = (typeof MASK_TRACK_SUFFIXES)[number];

/** Default value of each channel — the identity transform. */
export const MASK_TRACK_DEFAULTS: Record<MaskTrackSuffix, number> = {
	a: 1,
	b: 0,
	c: 0,
	d: 1,
	tx: 0,
	ty: 0,
};

export interface MaskAffine {
	a: number;
	b: number;
	c: number;
	d: number;
	tx: number;
	ty: number;
}

export const IDENTITY_MASK_AFFINE: MaskAffine = {
	a: 1,
	b: 0,
	c: 0,
	d: 1,
	tx: 0,
	ty: 0,
};

export function maskTrackProperty(maskId: string, suffix: MaskTrackSuffix): string {
	return `${MASK_TRACK_PREFIX}${maskId}.${suffix}`;
}

/**
 * Inverse of a seed→frame affine. Used by the on-canvas editor: handles are
 * drawn over the TRANSPORTED mask, so pointer edits arrive in frame space and
 * must be mapped back into the seed geometry the tracker composes from.
 * Degenerate matrices (tracking collapse) fall back to identity.
 */
export function invertMaskAffine(affine: MaskAffine): MaskAffine {
	const det = affine.a * affine.d - affine.b * affine.c;
	if (!Number.isFinite(det) || Math.abs(det) < 1e-9) return IDENTITY_MASK_AFFINE;
	const a = affine.d / det;
	const b = -affine.b / det;
	const c = -affine.c / det;
	const d = affine.a / det;
	return {
		a,
		b,
		c,
		d,
		tx: -(a * affine.tx + c * affine.ty),
		ty: -(b * affine.tx + d * affine.ty),
	};
}

export function isIdentityAffine(affine: MaskAffine): boolean {
	return (
		Math.abs(affine.a - 1) < 1e-9 &&
		Math.abs(affine.b) < 1e-9 &&
		Math.abs(affine.c) < 1e-9 &&
		Math.abs(affine.d - 1) < 1e-9 &&
		Math.abs(affine.tx) < 1e-9 &&
		Math.abs(affine.ty) < 1e-9
	);
}

/** True when the clip has any mask-affine track (cheap render-path guard). */
export function hasAnyMaskTrack(clipId: string): boolean {
	const tracks = getKeyframesDirect()[clipId];
	if (!tracks) return false;
	return Object.keys(tracks).some((key) => key.startsWith(MASK_TRACK_PREFIX));
}

/**
 * Sample one mask's tracked affine at clip-local time.
 * Returns null when the mask has no tracking track (static mask — the
 * caller keeps its memoized geometry path).
 */
export function sampleMaskTrackAffine(
	clipId: string,
	maskId: string,
	clipLocalMs: number,
): MaskAffine | null {
	const tracks = getKeyframesDirect()[clipId];
	if (!tracks) return null;
	const prefix = `${MASK_TRACK_PREFIX}${maskId}.`;
	const hasTrack = MASK_TRACK_SUFFIXES.some((suffix) => {
		const track = tracks[prefix + suffix];
		return !!track && track.keyframes.length > 0;
	});
	if (!hasTrack) return null;

	const sample = (suffix: MaskTrackSuffix): number => {
		const track = tracks[prefix + suffix];
		if (!track || track.keyframes.length === 0) return MASK_TRACK_DEFAULTS[suffix];
		return sampleKeyframeTrack(track, clipLocalMs);
	};
	const affine: MaskAffine = {
		a: sample("a"),
		b: sample("b"),
		c: sample("c"),
		d: sample("d"),
		tx: sample("tx"),
		ty: sample("ty"),
	};
	return isIdentityAffine(affine) ? null : affine;
}

/**
 * Map a mask's canvas-pixel geometry through the tracked affine.
 *
 * Fractions are taken against the DOM element size (the canvas the mask was
 * authored on), matching the native canonical mask space. Radii/sizes scale
 * by the transformed basis lengths — the same `hypot(a,b)` / `hypot(c,d)`
 * rule the evaluator applies — and custom paths (including bezier handles)
 * are transformed point-by-point.
 */
export function applyTrackedAffineToMask(
	mask: Mask,
	affine: MaskAffine,
	width: number,
	height: number,
): Mask {
	const w = Math.max(width, 1e-9);
	const h = Math.max(height, 1e-9);
	const mapPoint = (x: number, y: number): [number, number] => {
		const fx = x / w;
		const fy = y / h;
		return [
			(affine.a * fx + affine.c * fy + affine.tx) * w,
			(affine.b * fx + affine.d * fy + affine.ty) * h,
		];
	};
	const sx = Math.hypot(affine.a, affine.b);
	const sy = Math.hypot(affine.c, affine.d);

	if (mask.type === "custom") {
		const points = mask.points.map((p) => {
			const [x, y] = mapPoint(p.x, p.y);
			const mapped = { ...p, x, y };
			if (p.handleIn) mapped.handleIn = handle(mapPoint, p.handleIn);
			if (p.handleOut) mapped.handleOut = handle(mapPoint, p.handleOut);
			return mapped;
		});
		// Center is only used for rotation sampling; keep it consistent.
		const [cx, cy] = mapPoint(mask.centerX, mask.centerY);
		return { ...mask, points, centerX: cx, centerY: cy };
	}

	const centerX = mask.type === "oval" ? mask.centerX : mask.x + mask.width / 2;
	const centerY = mask.type === "oval" ? mask.centerY : mask.y + mask.height / 2;
	const [ncx, ncy] = mapPoint(centerX, centerY);

	if (mask.type === "oval") {
		return {
			...mask,
			centerX: ncx,
			centerY: ncy,
			radiusX: mask.radiusX * sx,
			radiusY: mask.radiusY * sy,
		};
	}

	const nw = mask.width * sx;
	const nh = mask.height * sy;
	return {
		...mask,
		x: ncx - nw / 2,
		y: ncy - nh / 2,
		width: nw,
		height: nh,
	};
}

function handle(
	mapPoint: (x: number, y: number) => [number, number],
	p: { x: number; y: number },
): { x: number; y: number } {
	const [x, y] = mapPoint(p.x, p.y);
	return { x, y };
}
