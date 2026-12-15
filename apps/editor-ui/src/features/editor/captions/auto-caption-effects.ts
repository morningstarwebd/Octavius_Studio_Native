/**
 * TXT-020 (N4) — canonical effects fragment for auto-generated captions.
 *
 * The header generation path previously wrote shorthand effects
 * (`glow: {radius, color, intensity}`, `stroke: {width, color}`,
 * `blur: {amount}`) that no live consumer reads: the player resolver,
 * dock, EffectsSection and the Rust IR all consume only the canonical
 * `{enabled, layers[]}` shapes, so the authored glow was invisible
 * everywhere and the stroke showed only through the legacy
 * `borderWidth` carrier. This fragment is the same authored styling in
 * canonical representation (forms taken from the established writers —
 * caption-template-apply layered effects and the clip-compat patches):
 *   glow   -> effects.glow   {enabled, layers[{color, blur, intensity, spread, opacity}]}
 *   stroke -> effects.stroke {enabled, layers[{color, width, opacity}]}
 *   blur   -> details.blur scalar (template-apply convention; inert on
 *             live consumers today, preserved faithfully)
 * Legacy stroke carriers are neutralised (borderWidth 0 /
 * borderColor "transparent") so they cannot double-apply through the
 * legacy fallbacks (TS else-if, Rust D13 append).
 *
 * TXT-028 (D4 ruling): the authored stroke shorthand width 0.06 is a
 * fraction of the generation fontSize (32, the header constant), so the
 * canonical layer emits the converted pixel width 1.92 instead of the
 * raw fraction. All other authored numbers preserved verbatim.
 */
export const AUTO_CAPTION_HIGHLIGHT_COLOR = "#A0D83E";

export function autoCaptionEffectsDetails() {
	return {
		effects: {
			glow: {
				enabled: true,
				layers: [
					{
						color: AUTO_CAPTION_HIGHLIGHT_COLOR,
						blur: 18,
						intensity: 1,
						spread: 0,
						opacity: 1,
					},
				],
			},
			stroke: {
				enabled: true,
				// 0.06 (authored fraction) x 32 (generation fontSize) = 1.92px.
				layers: [{ color: "#000000", width: 1.92, opacity: 1 }],
			},
		},
		blur: 2,
		borderWidth: 0,
		borderColor: "transparent",
	};
}
