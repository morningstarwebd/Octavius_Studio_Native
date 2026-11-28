/**
 * source-monitor-input.ts — defensive parsing of drop payload fields.
 * Invalid fields are rejected, never coerced to fabricated values.
 */
import type { SourceMediaType } from "./source-monitor-model";

export const RGBA_FILTERS = ["alpha", "red", "green", "blue"] as const;
export type RgbaFilter = (typeof RGBA_FILTERS)[number];

/** SVG feColorMatrix rows: greyscale channel views, white alpha view. */
export const CHANNEL_MATRIX: Record<RgbaFilter, string> = {
	alpha: "0 0 0 1 0  0 0 0 1 0  0 0 0 1 0  0 0 0 1 0",
	red: "1 0 0 0 0  1 0 0 0 0  1 0 0 0 0  0 0 0 1 0",
	green: "0 1 0 0 0  0 1 0 0 0  0 1 0 0 0  0 0 0 1 0",
	blue: "0 0 1 0 0  0 0 1 0 0  0 0 1 0 0  0 0 0 1 0",
};

export function normalizeSourceMediaType(value: unknown): SourceMediaType | null {
	return value === "video" || value === "audio" || value === "image" || value === "adjustment" || value === "colormatte" ? value : null;
}

export function sourceTextField(value: unknown): string | null {
	return typeof value === "string" && value.length > 0 ? value : null;
}

export function sourceNumberField(value: unknown): number | null {
	return typeof value === "number" && Number.isFinite(value) ? value : null;
}
