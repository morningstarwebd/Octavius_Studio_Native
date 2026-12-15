/**
 * animation-preview-style.ts — TXT-005.
 *
 * The animation gallery cards previously previewed every animation on
 * hardcoded placeholder words ("Your text here") in 15px system-ui white,
 * regardless of the selected clip's actual words or resolved style — so
 * the preview could not show how an animation would really look.
 *
 * These helpers give both duplicated cards (AnimationsSection's
 * TextAnimCard and the gallery's AnimCard) one shared behaviour:
 *   - words come from the selected clip (capped for tile width; the
 *     placeholder is only the no-words fallback);
 *   - text styling comes from the PLAYER's own style resolver
 *     (calculateTextStyles), so font, gradient fill, stroke, shadow/glow
 *     stack and box background in the tile match what the player would
 *     paint, with only the font size scaled down to tile size.
 */
import type { CSSProperties } from "react";
import { calculateTextStyles, resolveStrokePaintLayers } from "../../player/styles";

export const ANIM_PREVIEW_FALLBACK_WORDS = ["Your", "text", "here"];

/**
 * TXT-032D: all eligible stroke layers (Option A width-descending order)
 * scaled from clip space to tile space by the same tileFont/clipFont ratio
 * buildAnimPreviewTextStyle applies to shadow lengths. Used by the gallery
 * cards to render nested stroke rings as layered copies.
 */
export function resolveAnimPreviewStrokeLayers(
	details: Record<string, unknown> | undefined | null,
): { width: number; color: string }[] {
	const layers = resolveStrokePaintLayers((details ?? {}) as any);
	const clipFontRaw = Number((details as any)?.fontSize);
	const clipFontPx =
		Number.isFinite(clipFontRaw) && clipFontRaw > 0 ? clipFontRaw : 16;
	const scale = animPreviewFontSizePx(details?.fontSize) / clipFontPx;
	return layers.map((l) => ({ width: l.width * scale, color: l.color }));
}

/** Maximum words shown in a preview tile (motion preview, not full timing). */
export const ANIM_PREVIEW_MAX_WORDS = 8;

/**
 * Words to preview: the clip's actual words (trimmed, non-empty), capped
 * at ANIM_PREVIEW_MAX_WORDS, falling back to the placeholder only when
 * the clip has no words.
 */
export function resolveAnimPreviewWords(words: readonly string[] | undefined | null): string[] {
	const cleaned = (words ?? []).map((w) => w.trim()).filter((w) => w.length > 0);
	if (cleaned.length === 0) return [...ANIM_PREVIEW_FALLBACK_WORDS];
	return cleaned.slice(0, ANIM_PREVIEW_MAX_WORDS);
}

/**
 * Font size scaled from clip space to tile space: roughly 15px for a
 * typical 90px caption, clamped so legibility and tile height survive
 * extreme clip font sizes.
 */
export function animPreviewFontSizePx(fontSize: unknown): number {
	const n = typeof fontSize === "number" ? fontSize : Number(fontSize);
	if (!Number.isFinite(n) || n <= 0) return 15;
	return Math.max(11, Math.min(20, Math.round(n * 0.16)));
}

/**
 * Resolved preview text style for a clip's details bag: the player's
 * calculateTextStyles output (gradient/stroke/shadow/glow/box included)
 * with fontSize scaled for the tile. Layout-only properties that belong
 * to the player's absolute positioning are dropped.
 */
export function buildAnimPreviewTextStyle(
	details: Record<string, unknown> | undefined | null,
	// TXT-017 (D3): rendering domain forwarded to the player resolver.
	isCaptionClip?: boolean,
): CSSProperties {
	const resolved = calculateTextStyles((details ?? {}) as any, isCaptionClip) as Record<string, unknown>;
	const {
		position: _position,
		width: _width,
		marginLeft: _marginLeft,
		marginRight: _marginRight,
		display: _display,
		...textStyle
	} = resolved;
	const tileFontPx = animPreviewFontSizePx(details?.fontSize);
	// TXT-017 (D3): scale-aware tile rendering. The tile font is scaled by
	// tileFont/clipFont relative to clip space, so shadow-stack lengths
	// (glow radii AND shadow offsets, in text-shadow and in the gradient
	// drop-shadow filter) scale by the SAME ratio — the glow's size
	// relative to the glyphs is preserved at any text size. This is a
	// proportional rule, not a visibility floor: at 13px tile size a
	// clip-space 34px caption glow becomes ~5.5px and actually paints
	// (TXT-014 measured Chromium painting nothing for 66px blur on 13px
	// text). Clip font basis mirrors the resolver default (16) when the
	// details carry no finite fontSize.
	const clipFontRaw = Number((details as any)?.fontSize);
	const clipFontPx =
		Number.isFinite(clipFontRaw) && clipFontRaw > 0 ? clipFontRaw : 16;
	const shadowScale = tileFontPx / clipFontPx;
	const scalePxLengths = (v: unknown): unknown =>
		typeof v === "string"
			? v.replace(/(-?\d+(?:\.\d+)?)px/g, (_m, n: string) =>
					`${Number((parseFloat(n) * shadowScale).toFixed(2))}px`,
				)
			: v;
	return {
		...(textStyle as CSSProperties),
		fontSize: tileFontPx,
		textShadow: scalePxLengths(textStyle.textShadow) as CSSProperties["textShadow"],
		filter: scalePxLengths(textStyle.filter) as CSSProperties["filter"],
	};
}
