/**
 * Reusable Zod primitives for `clip.details.recordly` validation, split out of
 * `schema.ts`. Every builder repairs invalid values instead of rejecting them.
 */

import { z } from "zod";
import { normalizeClickEffectColor } from "./cursor";
import {
	DEFAULT_CROP_REGION,
	DEFAULT_PADDING,
	DEFAULT_ZOOM_DEPTH,
} from "./defaults";
import type { ZoomDepth } from "./types";

export const finite = (fallback: number) =>
	z
		.number()
		.refine((v) => Number.isFinite(v), { message: "must be finite" })
		.catch(fallback);

export const bounded = (min: number, max: number, fallback: number) =>
	finite(fallback).transform((v) => Math.min(max, Math.max(min, v)));

export const color = z
	.string()
	.regex(/^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/)
	.transform((v) => normalizeClickEffectColor(v))
	.catch("#FFFFFF");

export const zoomDepth = z
	.union([
		z.literal(1),
		z.literal(2),
		z.literal(3),
		z.literal(4),
		z.literal(5),
		z.literal(6),
	])
	.catch(DEFAULT_ZOOM_DEPTH) as unknown as z.ZodType<ZoomDepth>;

export const springSchema = z.object({
	stiffnessMultiplier: bounded(0.25, 3, 1),
	dampingMultiplier: bounded(0.25, 3, 1),
	massMultiplier: bounded(0.25, 3, 1),
});

export const paddingSchema = z.object({
	top: bounded(0, 250, DEFAULT_PADDING.top),
	bottom: bounded(0, 250, DEFAULT_PADDING.bottom),
	left: bounded(0, 250, DEFAULT_PADDING.left),
	right: bounded(0, 250, DEFAULT_PADDING.right),
	// RC-3: field-level isolation (mirrors Rust parse_padding): a junk
	// `linked` drops only this field, valid padding siblings survive.
	linked: z.boolean().optional().catch(undefined),
});

export const cropSchema = z.object({
	x: bounded(0, 1, 0),
	y: bounded(0, 1, 0),
	width: bounded(0, 1, 1),
	height: bounded(0, 1, 1),
});
