/**
 * text-style-defaults.ts — TXT-042 shared text-style resolver.
 *
 * Single canonical resolution of text-style properties for TS
 * rendering surfaces (dock via calculateTextStyles, animation
 * cards, dock container fallbacks). Precedence per property:
 * canonical key > legacy alias (mirroring Rust builder precedence:
 * color aliases fillColor/textColor, font_family snake key) >
 * shared default. Malformed values (empty/non-string/non-finite)
 * fall back to the default. Unknown keys are ignored, never mutated.
 *
 * Defaults align with Rust authoritative resolution where Rust is
 * canonical (color #FFFFFF — word_resolve read_word_defaults) and
 * with dock/factory norms where TS owns the surface (center align,
 * 64px fontSize fallback previously in caption-preview).
 */

export interface SharedTextStyle {
	fontFamily: string;
	fontWeight: string | number;
	fontStyle: string;
	textDecoration: string;
	letterSpacing: string | number;
	wordSpacing: string | number;
	lineHeight: string | number;
	textTransform: string;
	textAlign: string;
	color: string;
	fontSize: number;
	direction: string;
	writingMode: string;
}

export const SHARED_TEXT_STYLE_DEFAULTS: SharedTextStyle = {
	fontFamily: "Inter",
	fontWeight: "normal",
	fontStyle: "normal",
	textDecoration: "none",
	letterSpacing: "normal",
	wordSpacing: "normal",
	lineHeight: "normal",
	textTransform: "none",
	textAlign: "center",
	color: "#FFFFFF",
	fontSize: 64,
	direction: "ltr",
	writingMode: "horizontal-tb",
};

function asNonEmptyString(v: unknown): string | undefined {
	return typeof v === "string" && v.trim() !== "" ? v : undefined;
}

function pickString(
	d: Record<string, unknown>,
	keys: string[],
	fallback: string,
): string {
	for (const k of keys) {
		const v = asNonEmptyString(d[k]);
		if (v !== undefined) return v;
	}
	return fallback;
}

function resolveFontSize(...candidates: unknown[]): number {
	for (const v of candidates) {
		const n = typeof v === "number" ? v : typeof v === "string" ? Number(v) : NaN;
		if (Number.isFinite(n) && n > 0) return n;
	}
	return SHARED_TEXT_STYLE_DEFAULTS.fontSize;
}

function pickStringOrNumber(
	d: Record<string, unknown>,
	keys: string[],
	fallback: string | number,
): string | number {
	for (const k of keys) {
		const v = d[k];
		if (typeof v === "number" && Number.isFinite(v)) return v;
		const s = asNonEmptyString(v);
		if (s !== undefined) return s;
	}
	return fallback;
}

export function resolveSharedTextStyle(
	details: Record<string, unknown> | null | undefined,
): SharedTextStyle {
	const d: Record<string, unknown> = details ?? {};
	const D = SHARED_TEXT_STYLE_DEFAULTS;
	return {
		fontFamily: pickString(d, ["fontFamily", "font_family"], D.fontFamily),
		fontWeight: pickStringOrNumber(d, ["fontWeight", "font_weight"], D.fontWeight),
		fontStyle: pickString(d, ["fontStyle", "font_style"], D.fontStyle),
		textDecoration: pickString(d, ["textDecoration", "text_decoration"], D.textDecoration),
		letterSpacing: pickStringOrNumber(d, ["letterSpacing", "letter_spacing"], D.letterSpacing),
		wordSpacing: pickStringOrNumber(d, ["wordSpacing", "word_spacing"], D.wordSpacing),
		lineHeight: pickStringOrNumber(d, ["lineHeight", "line_height"], D.lineHeight),
		textTransform: pickString(d, ["textTransform", "text_transform"], D.textTransform),
		textAlign: pickString(d, ["textAlign", "text_align"], D.textAlign),
		color: pickString(d, ["color", "fillColor", "fill_color", "textColor", "text_color"], D.color),
		fontSize: resolveFontSize(d.fontSize, d.font_size),
		direction: pickString(d, ["direction"], D.direction),
		writingMode: pickString(d, ["writingMode", "writing_mode"], D.writingMode),
	};
}
