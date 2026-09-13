"use client";

import React, { useLayoutEffect, useMemo, useRef, useState } from "react";
import { useCurrentFrame, useVideoConfig } from "remotion";
import {
	type WordAnimationState,
} from "./caption-word-animations";
import { evaluateWordAnimationAtFrame } from "../../render/shared/caption-word-evaluator";
import {
	justifyContentForAlign,
	resolveLineAlignment,
} from "../../render/shared/caption-layout";
import { buildCaptionBoxStyle } from "../../render/shared/caption-box-style";

interface WordData {
	word: string;
	start: number;
	end: number;
	is_keyword?: boolean;
	is_power?: boolean;
}

interface WordBehavior {
	mode: string;
	layoutMode?: "straight" | "break";
	breakMode?: "splash" | "centre";
	// When layoutMode is "break", the surrounding (non-power) rows are
	// rendered at baseFontSize * breakRowScale. Defaults to 0.6 when
	// unset, which matches the small / BIG / small look used by the
	// Kalakar, Glow and Shadow preset families.
	breakRowScale?: number;
	isolatePower?: boolean;
	balance?: boolean;
	activeWordColor?: string;
	inactiveWordOpacity?: number;
	highlightBackground?: string;
}

interface CaptionWordRendererProps {
	words: WordData[];
	details: Record<string, unknown>;
	perWordEntryStyles?: Record<number, React.CSSProperties>;
}

interface EffectLayerBase {
	enabled?: boolean;
	opacity?: number;
}

interface ShadowLayer extends EffectLayerBase {
	x?: number;
	y?: number;
	blur?: number;
	color?: string;
}

interface GlowLayer extends EffectLayerBase {
	color?: string;
	blur?: number;
	intensity?: number;
	spread?: number;
}

interface StrokeLayer extends EffectLayerBase {
	color?: string;
	width?: number;
}

interface OutlineLayer extends EffectLayerBase {
	color?: string;
	width?: number;
	offset?: number;
}

interface EffectsBundle {
	shadow?: { enabled: boolean; layers: ShadowLayer[] };
	glow?: { enabled: boolean; layers: GlowLayer[] };
	stroke?: { enabled: boolean; layers: StrokeLayer[] };
	outline?: { enabled: boolean; layers: OutlineLayer[] };
}

// Hoisted module-level singleton so settledState in wordAnimations
// is referentially stable across frames. This lets React.memo on
// CaptionWord skip re-renders for the common case of a word whose
// entry animation has already finished.
const SETTLED_STATE: WordAnimationState = Object.freeze({
	opacity: 1,
	scale: 1,
	translateX: 0,
	translateY: 0,
}) as WordAnimationState;


// Straight-layout auto-shrink: when the natural one-line width overflows the
// available container width, scale the inner text row down (CSS transform) so
// every word still fits on a single line. The outer container is left fully
// untouched. The scale never touches the words themselves, so per-word
// effects (shadow, glow, stroke, outline, gradient, animation transforms)
// keep working exactly as before.
function useStraightScale({
	enabled,
	wordAnimations,
	fps,
	wordSpacingPx,
	details,
}: {
	enabled: boolean;
	wordAnimations: unknown[];
	fps: number;
	wordSpacingPx: number;
	details: Record<string, unknown>;
}): [number, (el: HTMLDivElement | null) => void] {
	const ref = useRef<HTMLDivElement | null>(null);
	const [scale, setScale] = useState(1);
	useLayoutEffect(() => {
		if (!enabled) return;
		const el = ref.current;
		if (!el) return;
		const parent = el.parentElement;
		if (!parent) return;
		const available = parent.clientWidth;
		const natural = el.scrollWidth;
		if (available <= 0 || natural <= 0) return;
		const minScale = 0.5;
		const next = natural > available
			? Math.max(minScale, available / natural)
			: 1;
		setScale((prev) => (Math.abs(prev - next) > 0.001 ? next : prev));
	}, [
		enabled,
		// Removed wordAnimations — it changes every frame causing
		// unnecessary layout reflow via scrollWidth measurement.
		// Scale only depends on text metrics, not animation state.
		fps,
		wordSpacingPx,
		details.fontSize,
		details.fontFamily,
		details.fontWeight,
		details.letterSpacing,
		details.textTransform,
	]);
	const setRef = (el: HTMLDivElement | null) => { ref.current = el; };
	return [scale, setRef];
}


function getWordColor(
	word: WordData,
	isActive: boolean,
	isAppeared: boolean,
	wordBehavior: WordBehavior | undefined,
	defaults: {
		color: string;
		activeColor: string;
		appearedColor: string;
		isKeywordColor: string;
	},
	perWordColors?: Record<number, string>,
	wordIndex?: number,
): string {
	const override =
		perWordColors && wordIndex !== undefined
			? perWordColors[wordIndex]
			: undefined;
	if (override) return override;
	const mode = wordBehavior?.mode ?? "plain";

	if (mode === "keywordHighlight") {
		if (word.is_power || word.is_keyword) {
			return defaults.isKeywordColor !== "transparent"
				? defaults.isKeywordColor
				: (wordBehavior?.activeWordColor ?? defaults.activeColor);
		}
		return defaults.color;
	}

	if (mode === "currentWord") {
		if (isActive) return wordBehavior?.activeWordColor ?? defaults.activeColor;
		if (isAppeared) return defaults.appearedColor;
		return defaults.color;
	}

	if (mode === "bubbleHighlight" || mode === "singleWordPunch") {
		if (word.is_power || word.is_keyword) {
			return wordBehavior?.activeWordColor ?? "#FFFFFF";
		}
		return defaults.color;
	}

	if (mode === "blurInactive" || mode === "glass") {
		return defaults.color;
	}

	// plain, doubleLine, stackedLines, splitBlocks, retroPixel
	if (isActive) return wordBehavior?.activeWordColor ?? defaults.activeColor;
	if (isAppeared) return defaults.appearedColor;
	return defaults.color;
}

function getWordOpacity(
	word: WordData,
	isActive: boolean,
	isAppeared: boolean,
	wordBehavior: WordBehavior | undefined,
	animationState: WordAnimationState,
): number {
	const mode = wordBehavior?.mode ?? "plain";
	const baseOpacity = animationState.opacity;

	if (mode === "blurInactive") {
		// Respect the entry animation while it is running so presets like
		// Kalakar Word (wordReveal: opacity 0 -> 1, blur 8 -> 0) can
		// actually pop each word in from invisible -> blurred -> sharp.
		// Once the entry settles, fall back to the legacy contract:
		// future words are dim, past/active words are full opacity.
		if (animationState.opacity < 1) return baseOpacity;
		if (!isAppeared) return wordBehavior?.inactiveWordOpacity ?? 0.4;
		return baseOpacity;
	}

	if (mode === "glass") {
		return isActive ? 1 : 0.7;
	}

	return baseOpacity;
}

function getWordBackground(
	word: WordData,
	isActive: boolean,
	wordBehavior: WordBehavior | undefined,
): string | undefined {
	const mode = wordBehavior?.mode ?? "plain";

	if (mode === "bubbleHighlight" && (word.is_power || word.is_keyword)) {
		return wordBehavior?.highlightBackground ?? "rgba(72, 166, 128, 1)";
	}

	if (mode === "singleWordPunch" && (word.is_power || word.is_keyword)) {
		return wordBehavior?.highlightBackground ?? "rgba(244, 134, 1, 1)";
	}

	if (mode === "splitBlocks" && isActive) {
		return "rgba(255, 255, 255, 0.1)";
	}

	return undefined;
}

function getWordPadding(
	word: WordData,
	wordBehavior: WordBehavior | undefined,
): string {
	const mode = wordBehavior?.mode ?? "plain";

	if (mode === "bubbleHighlight" && (word.is_power || word.is_keyword)) {
		return "2px 8px";
	}

	if (mode === "singleWordPunch" && (word.is_power || word.is_keyword)) {
		return "4px 12px";
	}

	return "0 0.2em";
}

function getWordBorderRadius(
	word: WordData,
	wordBehavior: WordBehavior | undefined,
): string {
	const mode = wordBehavior?.mode ?? "plain";

	if (mode === "bubbleHighlight" && (word.is_power || word.is_keyword)) {
		return "999px";
	}

	if (mode === "singleWordPunch" && (word.is_power || word.is_keyword)) {
		return "6px";
	}

	if (mode === "splitBlocks") {
		return "4px";
	}

	return "0";
}

// Apply per-layer opacity to a color string. Accepts #rrggbb or rgba(...).
function applyOpacityToColor(color: string, opacity: number): string {
	if (opacity === undefined || opacity === null) return color;
	const o = Math.max(0, Math.min(1, Number(opacity)));
	if (color.startsWith("#")) {
		const hex = color.slice(1);
		const expanded =
			hex.length === 3
				? hex
						.split("")
						.map((c) => c + c)
						.join("")
				: hex;
		if (expanded.length === 8) {
			const r = parseInt(expanded.slice(0, 2), 16);
			const g = parseInt(expanded.slice(2, 4), 16);
			const b = parseInt(expanded.slice(4, 6), 16);
			const aHex = parseInt(expanded.slice(6, 8), 16) / 255;
			return `rgba(${r}, ${g}, ${b}, ${aHex * o})`;
		}
		if (expanded.length !== 6) return color;
		const r = parseInt(expanded.slice(0, 2), 16);
		const g = parseInt(expanded.slice(2, 4), 16);
		const b = parseInt(expanded.slice(4, 6), 16);
		return `rgba(${r}, ${g}, ${b}, ${o})`;
	}
	if (color.startsWith("rgb(")) {
		return color.replace("rgb(", "rgba(").replace(")", `, ${o})`);
	}
	if (color.startsWith("rgba(")) {
		const m = color.match(/rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([0-9.]+)\s*\)/);
		if (m) {
			const baseA = parseFloat(m[4]);
			return `rgba(${m[1]}, ${m[2]}, ${m[3]}, ${baseA * o})`;
		}
		return color.replace(/,[\s]*[0-9.]+\)$/, `, ${o})`);
	}
	return color;
}

const CaptionWord: React.FC<{
	word: WordData;
	wordIndex: number;
	offsetMs: number;
	fps: number;
	details: Record<string, unknown>;
	animationState: WordAnimationState;
	isActive: boolean;
	isAppeared: boolean;
	wordSpacingPx: number;
	isLastInRow: boolean;
	rowFontSize?: number;
	entryStyle?: React.CSSProperties;
}> = React.memo(
	({
		word,
		wordIndex,
		offsetMs,
		fps,
		details,
		animationState,
		isActive,
		isAppeared,
		wordSpacingPx,
		isLastInRow,
		rowFontSize,
		entryStyle,
	}) => {
		const wordBehavior = details.wordBehavior as WordBehavior | undefined;
		const mode = wordBehavior?.mode ?? "plain";

		const defaults = {
			color: (details.color as string) ?? "#FFFFFF",
			activeColor: (details.activeColor as string) ?? "#FFD700",
			appearedColor: (details.appearedColor as string) ?? "#FFFFFF",
			isKeywordColor: (details.isKeywordColor as string) ?? "transparent",
		};

		const effects = (details as any).effects as EffectsBundle | undefined;

		// Per-word overrides driven by the per-selection toolbar in the
		// Subtitle Edit panel. They take precedence over the global
		// typography / decoration / position values.
		const perWordColors =
			(details.wordColors as Record<number, string> | undefined) ?? {};
		const perWordDecorations =
			(details.wordDecorations as Record<number, string> | undefined) ?? {};
		const perWordWeights =
			(details.wordWeights as Record<number, string> | undefined) ?? {};
		const perWordSizes =
			(details.wordSizes as Record<number, number> | undefined) ?? {};
		const perWordLetterSpacings =
			(details.wordLetterSpacings as
				| Record<number, string>
				| undefined) ?? {};
		const perWordWordSpacings =
			(details.wordWordSpacings as Record<number, number> | undefined) ?? {};
		const perWordOpacities =
			(details.wordOpacities as Record<number, number> | undefined) ?? {};
		const perWordFontFamilies =
			(details.wordFontFamilies as
				| Record<number, string>
				| undefined) ?? {};
		const perWordFontStyles =
			(details.wordFontStyles as Record<number, string> | undefined) ?? {};
		const perWordTextTransforms =
			(details.wordTextTransforms as Record<number, string> | undefined) ?? {};
		const perWordXs =
			(details.wordXs as Record<number, number> | undefined) ?? {};
		const perWordYs =
			(details.wordYs as Record<number, number> | undefined) ?? {};
		const perWordRotations =
			(details.wordRotations as Record<number, number> | undefined) ?? {};
		const perWordScales =
			(details.wordScales as Record<number, number> | undefined) ?? {};
		const wordShadowsMap =
			(details.wordShadows as Record<number, ShadowLayer[]> | undefined) ?? {};
		const wordGlowsMap =
			(details.wordGlows as Record<number, GlowLayer[]> | undefined) ?? {};
		const wordStrokesMap =
			(details.wordStrokes as Record<number, StrokeLayer[]> | undefined) ?? {};
		const wordOutlinesMap =
			(details.wordOutlines as Record<number, OutlineLayer[]> | undefined) ?? {};
		const perWordShadows = wordShadowsMap[wordIndex] ?? [];
		const perWordGlows = wordGlowsMap[wordIndex] ?? [];
		const perWordStrokes = wordStrokesMap[wordIndex] ?? [];
		const perWordOutlines = wordOutlinesMap[wordIndex] ?? [];
		const perWordGradients =
			(details.wordGradients as Record<number, any> | undefined) ?? {};
		const perWordBackgrounds =
			(details.wordBackgrounds as Record<number, Record<string, any>> | undefined) ?? {};

		const isKeyword = word.is_power || word.is_keyword;

		// Resolve text color (per-word override wins, then behavior mode).
		const textColor = getWordColor(
			word,
			isActive,
			isAppeared,
			wordBehavior,
			defaults,
			perWordColors,
			wordIndex,
		);

		// Resolve decoration (per-word override OR global).
		const resolvedDecoration =
			perWordDecorations[wordIndex] ??
			(details.textDecoration as string | undefined) ??
			"none";

		// Resolve font props (per-word override OR global).
		const resolvedWeight = perWordWeights[wordIndex]
			? (perWordWeights[wordIndex] as any)
			: (details.fontWeight as any) ??
				(mode === "keywordHighlight" && isKeyword ? 800 : undefined);
		const resolvedFontStyle =
			perWordFontStyles[wordIndex] ??
			((details.fontStyle as string) || undefined);
		const resolvedFontSize =
			perWordSizes[wordIndex] ??
			rowFontSize ??
			(details.fontSize as number | undefined);
		const resolvedFontFamily =
			perWordFontFamilies[wordIndex] ??
			((details.fontFamily as string) || undefined);
		const resolvedLetterSpacing =
			perWordLetterSpacings[wordIndex] ??
			((details.letterSpacing as string) || undefined);
		const resolvedTextTransform =
			perWordTextTransforms[wordIndex] ??
			((details.textTransform as string) || undefined);

		// Resolve gradient (per-word override OR global).
		const perWordGradient = perWordGradients[wordIndex];
		const globalGradient = details.textGradient as
			| { enabled?: boolean; type?: string; colorA?: string; colorB?: string; angle?: number; gradient?: string }
			| undefined;
		const resolvedGradient = perWordGradient ?? (globalGradient?.enabled ? globalGradient : undefined);

		// Compute gradient CSS properties if gradient is active.
		const gradientBackground =
			resolvedGradient?.gradient ||
			(resolvedGradient?.type === "radial"
				? `radial-gradient(circle, ${resolvedGradient.colorA || "#ffffff"}, ${resolvedGradient.colorB || "#c4b5fd"})`
				: `linear-gradient(${resolvedGradient?.angle ?? 90}deg, ${resolvedGradient?.colorA || "#ffffff"}, ${resolvedGradient?.colorB || "#c4b5fd"})`);

		// Combine transform (animation state + per-word offset).
		const transformParts: string[] = [];
		if (animationState.scale !== 1) {
			transformParts.push(`scale(${animationState.scale})`);
		}
		if (animationState.translateX !== 0 || animationState.translateY !== 0) {
			transformParts.push(
				`translate(${animationState.translateX}px, ${animationState.translateY}px)`,
			);
		}
		const perWordX = perWordXs[wordIndex] ?? 0;
		const perWordY = perWordYs[wordIndex] ?? 0;
		const perWordRot = perWordRotations[wordIndex] ?? 0;
		if (perWordX !== 0 || perWordY !== 0) {
			transformParts.push(
				`translate(${perWordX}px, ${perWordY}px)`,
			);
		}
		if (perWordRot !== 0) {
			transformParts.push(`rotate(${perWordRot}deg)`);
		}
		const perWordScale = perWordScales[wordIndex];
		if (perWordScale !== undefined && perWordScale !== 1) {
			transformParts.push(`scale(${perWordScale})`);
		}
		const transform =
			transformParts.length > 0 ? transformParts.join(" ") : undefined;

		// Resolve opacity (per-word override OR base).
		const baseOpacity = getWordOpacity(
			word,
			isActive,
			isAppeared,
			wordBehavior,
			animationState,
		);
		const perWordOpacity = perWordOpacities[wordIndex];
		const finalOpacity =
			perWordOpacity !== undefined ? perWordOpacity : baseOpacity;

		// Build textShadow from per-word effects + global effects.
		// Per-word effects take precedence when present.
		const textShadows: string[] = [];

		const usePerWordShadows = perWordShadows.length > 0;
		const usePerWordGlows = perWordGlows.length > 0;
		const usePerWordStrokes = perWordStrokes.length > 0;
		const usePerWordOutlines = perWordOutlines.length > 0;

		const shadowLayers = usePerWordShadows
			? perWordShadows
			: effects?.shadow?.enabled
				? effects.shadow.layers
				: [];
		for (const l of shadowLayers) {
			if (l.enabled === false) continue;
			const color = applyOpacityToColor(
				l.color ?? "#000000",
				l.opacity ?? 0.5,
			);
			textShadows.push(
				`${l.x ?? 0}px ${l.y ?? 0}px ${l.blur ?? 0}px ${color}`,
			);
		}

		const glowLayers = usePerWordGlows
			? perWordGlows
			: effects?.glow?.enabled
				? effects.glow.layers
				: [];
		for (const l of glowLayers) {
			if (l.enabled === false) continue;
			const intensity = l.intensity ?? 1;
			const radius = (l.blur ?? 18);
			// Spread widens the shared radius BEFORE the ×0.4 second pass is
			// derived — mirrors the native GlowIR emission exactly.
			const spread = (l as GlowLayer).spread ?? 0;
			const r = Math.min(radius, 14) * intensity + spread;
			const color = applyOpacityToColor(
				l.color ?? "#FFFFFF",
				l.opacity ?? 1,
			);
			textShadows.push(
				`0 0 ${r}px ${color}, 0 0 ${r * 0.4}px ${color}`,
			);
		}

		// Legacy single-shadow / glow fallback (only when no new effects
		// are defined and no per-word overrides are present).
		if (
			!usePerWordShadows &&
			!effects?.shadow?.enabled &&
			details.boxShadow &&
			mode !== "keywordHighlight"
		) {
			const bs = details.boxShadow as {
				x: number;
				y: number;
				blur: number;
				color: string;
			};
			textShadows.push(
				`${bs.x}px ${bs.y}px ${bs.blur}px ${bs.color}`,
			);
		}
		if (
			!usePerWordGlows &&
			!effects?.glow?.enabled &&
			details.glow &&
			mode !== "keywordHighlight"
		) {
			const gl = details.glow as {
				radius?: number;
				blur?: number;
				color: string;
				intensity?: number;
				spread?: number;
			};
			const intensity = gl.intensity ?? 1;
			const radius = gl.blur ?? gl.radius ?? 18;
			const r = Math.min(radius, 14) * intensity + (gl.spread ?? 0);
			textShadows.push(
				`0 0 ${r}px ${gl.color}, 0 0 ${r * 0.4}px ${gl.color}`,
			);
		}

		// Special-case: keywordHighlight / pulseGlow uses a fresh glow
		// radius/color from details.glow, not the new effects shape.
		if (mode === "keywordHighlight" || mode === "pulseGlow") {
			const gl = details.glow as
				| { radius?: number; color?: string; intensity?: number; spread?: number }
				| null;
			if (gl && (mode === "pulseGlow" || (isKeyword && isActive))) {
				const intensity = gl.intensity ?? 1;
				const r = Math.min(gl.radius ?? 24, 14) * intensity + (gl.spread ?? 0);
				textShadows.push(
					`0 0 ${r}px ${gl.color ?? "#C8FF00"}, 0 0 ${r * 0.4}px ${gl.color ?? "#C8FF00"}`,
				);
			}
		}

		const finalTextShadow =
			textShadows.length > 0 ? textShadows.join(", ") : undefined;

		// Stroke layer (per-word OR global).
		const strokeLayers = usePerWordStrokes
			? perWordStrokes
			: effects?.stroke?.enabled
				? effects.stroke.layers
				: [];
		let strokeColor: string | undefined;
		let strokeWidth: number | undefined;
		for (const l of strokeLayers) {
			if (l.enabled === false) continue;
			strokeColor = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 1);
			strokeWidth = l.width;
			break;
		}
		// Legacy stroke fallback (keyword highlight + borderWidth).
		if (!strokeWidth) {
			const strokeEffect =
				mode === "keywordHighlight" && isKeyword && isActive
					? ((details.effects as { stroke?: { width: number; color: string } } | null)
							?.stroke ?? null)
					: null;
			if (strokeEffect && strokeEffect.width > 0) {
				strokeColor = strokeEffect.color;
				strokeWidth = strokeEffect.width;
			} else if (details.borderWidth && (details.borderWidth as number) > 0) {
				strokeColor = (details.borderColor as string) || "#000000";
				strokeWidth = details.borderWidth as number;
			}
		}

		// Outline layer (per-word OR global).
		const outlineLayers = usePerWordOutlines
			? perWordOutlines
			: effects?.outline?.enabled
				? effects.outline.layers
				: [];
		let outlineColor: string | undefined;
		let outlineWidth: number | undefined;
		for (const l of outlineLayers) {
			if (l.enabled === false) continue;
			outlineColor = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 1);
			outlineWidth = l.width;
			break;
		}

		// Blur for inactive words (legacy mode).
		// Read from wordBlurAmount first (set by presets for blurInactive
		// mode to avoid container-level blur), fall back to details.blur.
		const blurAmount =
			mode === "blurInactive" && !isActive && isAppeared
				? ((details.wordBlurAmount as number) ?? (details.blur as number) ?? 3)
				: 0;

		// Per-word word-spacing margin (CSS word-spacing has no effect on
		// flex children, so we apply it as a right margin per word).
		// Row alignment is handled by the row container's justifyContent
		// (resolved from per-word textAlign overrides by the evaluator),
		// so words carry no margin-auto alignment here.
		const wordWordSpacingPx = perWordWordSpacings[wordIndex] ?? wordSpacingPx;
		const marginRight =
			wordWordSpacingPx > 0 && !isLastInRow ? `${wordWordSpacingPx}px` : undefined;
		// Behavior-mode background / padding / radius (legacy).
		const background = getWordBackground(word, isActive, wordBehavior);
		const padding = getWordPadding(word, wordBehavior);
		const borderRadius = getWordBorderRadius(word, wordBehavior);

		// Per-word text-shadow override: if the user explicitly disabled
		// effects for this word by passing an empty list, suppress the
		// legacy shadow.
		const finalTextShadowValue = usePerWordShadows
			? finalTextShadow
			: perWordShadows.length === 0 &&
				  (effects?.shadow?.enabled || effects?.glow?.enabled)
				? finalTextShadow
				: finalTextShadow;

		// Per-word box background.
		// Some templates (Ali Abdaal / splitBlocks, Zero Gravity /
		// stackedLines, Editing Skool / singleWordPunch) want the container
		// `colors.background` painted on every word. We support that by
		// falling back to the container's box fields when:
		//   - the container has boxBackgroundEnabled + a non-transparent
		//     boxColor,
		//   - the word does not have an explicit per-word override,
		//   - the template's wordBehavior.mode is in the "boxed" set.
		// Plain + Keyword + Glass modes are left alone so the container
		// box (when present) shows through, matching the gallery preview.
		const containerBoxOn = details.boxBackgroundEnabled === true;
		const containerBoxColor = (details.boxColor as string) ?? "transparent";
		const containerBoxHasColor =
			containerBoxOn && containerBoxColor && containerBoxColor !== "transparent";
		const wbgExplicit = perWordBackgrounds[wordIndex];
		const wbgHasExplicit = !!wbgExplicit && wbgExplicit.boxBackgroundEnabled === true;
		// skipFallbackForKeyword: keyword bubbles (bubbleHighlight /
		// singleWordPunch) paint their own highlightBackground color on
		// the keyword word, so we leave that word alone to avoid a flash
		// of the container color underneath.
		const skipFallbackForKeyword =
			(mode === "bubbleHighlight" || mode === "singleWordPunch") &&
			(word.is_power || word.is_keyword);
		// For splitBlocks: the container keeps ONE unified background, so
		// per-word fallback is unnecessary (would create a double background).
		// For stackedLines/doubleLine: line-level divs handle their own
		// background, so per-word fallback is also unnecessary.
		// Only singleWordPunch and bubbleHighlight paint per-word backgrounds
		// (keyword gets a different color, so fallback fills the rest).
		const WORD_LEVEL_BOXED_MODES = new Set([
			"singleWordPunch",
			"bubbleHighlight",
		]);
		const useFallbackWbg =
			!wbgHasExplicit &&
			containerBoxHasColor &&
			WORD_LEVEL_BOXED_MODES.has(mode) &&
			!skipFallbackForKeyword;
		const fallbackWbg: Record<string, any> | null = useFallbackWbg
			? {
				boxBackgroundEnabled: true,
				boxColor: containerBoxColor,
				boxOpacity: (details.boxOpacity as number) ?? 1,
				boxStyle: "solid",
				boxRadius: (details.boxRadius as number) ?? 8,
				boxRadiusTL: (details.boxRadiusTL as number) ?? (details.boxRadius as number) ?? 8,
				boxRadiusTR: (details.boxRadiusTR as number) ?? (details.boxRadius as number) ?? 8,
				boxRadiusBL: (details.boxRadiusBL as number) ?? (details.boxRadius as number) ?? 8,
				boxRadiusBR: (details.boxRadiusBR as number) ?? (details.boxRadius as number) ?? 8,
				boxPaddingX: (details.boxPaddingX as number) ?? 16,
				boxPaddingY: (details.boxPaddingY as number) ?? 8,
			}
			: null;
		const wbg = fallbackWbg ?? wbgExplicit;
		const hasWordBg = wbg?.boxBackgroundEnabled;
		const wbgFillType = hasWordBg ? (wbg.boxStyle as string) ?? "solid" : "solid";
		const wbgShadow = hasWordBg ? wbg.boxShadow2 : undefined;
		const wbgShadowCss = wbgShadow?.enabled
			? `${wbgShadow.x ?? 0}px ${wbgShadow.y ?? 0}px ${wbgShadow.blur ?? 0}px ${wbgShadow.color ?? "#000000"}`
			: undefined;

		const wbgGradientBg = hasWordBg && wbgFillType === "gradient"
			? wbg.boxGradientType === "radial"
				? `radial-gradient(circle, ${wbg.boxGradientColorA ?? "#ffffff"}, ${wbg.boxGradientColorB ?? "#c4b5fd"})`
				: `linear-gradient(${wbg.boxGradientAngle ?? 90}deg, ${wbg.boxGradientColorA ?? "#ffffff"}, ${wbg.boxGradientColorB ?? "#c4b5fd"})`
			: undefined;

		const style: React.CSSProperties = {
			display: "inline-block",
			color: resolvedGradient ? "transparent" : textColor,
			opacity: finalOpacity,
			padding: hasWordBg ? `${(wbg.boxPaddingY ?? 4)}px ${(wbg.boxPaddingX ?? 8)}px` : padding,
			borderRadius: hasWordBg
				? `${wbg.boxRadiusTL ?? wbg.boxRadius ?? 4}px ${wbg.boxRadiusTR ?? wbg.boxRadius ?? 4}px ${wbg.boxRadiusBR ?? wbg.boxRadius ?? 4}px ${wbg.boxRadiusBL ?? wbg.boxRadius ?? 4}px`
				: borderRadius,
			backgroundColor: hasWordBg
				? wbgFillType === "glass"
					? `rgba(255, 255, 255, ${(wbg.boxOpacity ?? 0.8) * 0.15})`
					: wbgFillType === "gradient"
						? undefined
						: applyOpacityToColor(wbg.boxColor ?? "#000000", wbg.boxOpacity ?? 0.8)
				: background,
			backgroundImage: resolvedGradient ? gradientBackground : wbgGradientBg,
			backgroundClip: resolvedGradient ? "text" : undefined,
			WebkitBackgroundClip: resolvedGradient ? "text" : undefined,
			border: hasWordBg && wbg.boxBorderWidth > 0
				? `${wbg.boxBorderWidth}px solid ${wbg.boxBorderColor ?? "#ffffff"}`
				: undefined,
			boxShadow: wbgShadowCss,
			backdropFilter: hasWordBg && (wbg.boxBlur > 0 || wbgFillType === "glass")
				? `blur(${wbgFillType === "glass" ? Math.max(wbg.boxBlur ?? 0, 12) : wbg.boxBlur}px)`
				: undefined,
			WebkitBackdropFilter: hasWordBg && (wbg.boxBlur > 0 || wbgFillType === "glass")
				? `blur(${wbgFillType === "glass" ? Math.max(wbg.boxBlur ?? 0, 12) : wbg.boxBlur}px)`
				: undefined,
			transform,
			textShadow: finalTextShadowValue,
			WebkitTextStroke: strokeWidth
				? `${strokeWidth}px ${strokeColor}`
				: undefined,
			paintOrder: "stroke fill",
			filter:
				blurAmount > 0 ? `blur(${blurAmount}px)` : animationState.filter,
			transition: "none",
			fontWeight: resolvedWeight,
			fontStyle: resolvedFontStyle as any,
			fontSize: resolvedFontSize,
			fontFamily: resolvedFontFamily,
			letterSpacing:
				resolvedLetterSpacing ?? (mode === "retroPixel" ? "2px" : undefined),
			textDecoration: resolvedDecoration,
			textTransform: resolvedTextTransform as any,
			marginRight,
		};

		// Outline is rendered as an outer wrapper span so the layer order
		// is text → stroke → outline (CSS comma WebkitTextStroke is
		// unreliable across browsers).
		if (outlineWidth && outlineColor) {
			const outlineOnlyStyle: React.CSSProperties = {
				WebkitTextStroke: `${outlineWidth}px ${outlineColor}`,
				paintOrder: "stroke fill",
				color: "transparent",
			};
			const wordEl = (
				<span style={outlineOnlyStyle} aria-hidden>
					<span style={style}>{word.word}</span>
				</span>
			);
			return entryStyle ? <span style={entryStyle}>{wordEl}</span> : wordEl;
		}

		const wordEl = <span style={style}>{word.word}</span>;
		return entryStyle ? <span style={entryStyle}>{wordEl}</span> : wordEl;
	},
);

CaptionWord.displayName = "CaptionWord";

/**
 * Compute line breaks for Break layout mode.
 *
 * Rules:
 *   - Maximum 3 lines
 *   - Power word always occupies center line (isolated)
 *   - Regular words distributed above and below the power word
 *   - Symmetry preferred when possible
 */
function computeBreakLineBreaks(
	words: WordData[],
	_wb: WordBehavior,
): number[] {
	if (words.length <= 1) return [];

	// Find the power word index
	const powerIdx = words.findIndex((w) => w.is_power || w.is_keyword);
	if (powerIdx < 0) return [];

	const beforeCount = powerIdx;
	const afterCount = words.length - powerIdx - 1;

	// Only power word — no breaks needed
	if (beforeCount === 0 && afterCount === 0) return [];

	const breaks: number[] = [];

	// Line 1: words before the power word
	if (beforeCount > 0) {
		breaks.push(powerIdx); // break after last word before power word
	}

	// Line 2: power word (isolated)
	// Line 3: words after the power word
	if (afterCount > 0) {
		breaks.push(powerIdx + 1); // break after power word
	}

	return breaks;
}

const CaptionWordRenderer: React.FC<CaptionWordRendererProps> = ({
	words,
	details,
	perWordEntryStyles,
}) => {
	const frame = useCurrentFrame();
	const { fps } = useVideoConfig();

	const wordBehavior = details.wordBehavior as WordBehavior | undefined;
	const mode = wordBehavior?.mode ?? "plain";
	const animationKey = (details.animation as string) ?? "none";
	const animationDuration =
		((details.animationDuration as number) ?? 200) / 1000;
	const perWordStaggerMs = (details.perWordStaggerMs as number) ?? 0;

	// Container styles
	const containerStyle: React.CSSProperties = useMemo(() => {
		const textAlign = (details.textAlign as string) ?? "center";
		const backdropBlur = (details.backdropBlur as number) ?? 0;
		// Resolve background + padding. The "new" box fields
		// (boxBackgroundEnabled / boxColor / boxOpacity / boxPaddingX/Y)
		// are what the preset dispatcher writes today and what the
		// BackgroundSection in the edit panel binds its sliders to. When
		// the box is on we use those, otherwise we fall back to the legacy
		// backgroundColor / containerPaddingX/Y fields so older clips and
		// direct panel edits still render correctly.
		const boxOn = details.boxBackgroundEnabled === true;
		const boxColorRaw = (details.boxColor as string) ?? "transparent";
		const boxOpacity =
			typeof details.boxOpacity === "number"
				? (details.boxOpacity as number)
				: 1;
		const boxPx = (details.boxPaddingX as number) ?? 16;
		const boxPy = (details.boxPaddingY as number) ?? 8;
		// Use boxRadius* fields (pixel values) for the container border
		// radius, not details.borderRadius (which is a percentage used by
		// calculateContainerStyles on the outer AbsoluteFill).
		const boxRadiusLinked = (details.boxRadiusLinked as boolean) !== false;
		const boxRadius = (details.boxRadius as number) ?? 8;
		const boxRadiusTL = (details.boxRadiusTL as number) ?? boxRadius;
		const boxRadiusTR = (details.boxRadiusTR as number) ?? boxRadius;
		const boxRadiusBL = (details.boxRadiusBL as number) ?? boxRadius;
		const boxRadiusBR = (details.boxRadiusBR as number) ?? boxRadius;

		// For modes where line-level divs handle their own background
		// (stackedLines, doubleLine), don't apply box background on the
		// outer container to avoid double/triple backgrounds.
		// For splitBlocks, singleWordPunch, bubbleHighlight: the container
		// keeps ONE unified background; per-word fallback is suppressed
		// separately so words stay transparent inside the container box.
		const wb = details.wordBehavior as { mode?: string } | undefined;
		const mode = wb?.mode ?? "plain";
		const LINE_LEVEL_MODES = new Set([
			"stackedLines",
			"doubleLine",
		]);
		const containerHandlesBg = boxOn && !LINE_LEVEL_MODES.has(mode);

		const bg =
			containerHandlesBg && boxColorRaw && boxColorRaw !== "transparent"
				? boxColorRaw
				: ((details.backgroundColor as string) ?? "transparent");
		const bgAlpha =
			containerHandlesBg && boxColorRaw && boxColorRaw !== "transparent"
				? boxOpacity
				: 1;
		const paddingX =
			containerHandlesBg
				? boxPx
				: ((details.containerPaddingX as number) ?? 0);
		const paddingY =
			containerHandlesBg
				? boxPy
				: ((details.containerPaddingY as number) ?? 0);
		const wordSpacingPx =
			parseFloat(String(details.wordSpacing ?? "0")) || 0;
		// `justify` has no effect on flex children via CSS text-align, so we
		// map it to flex `space-between` on each row.
		const flexJustify =
			textAlign === "center"
				? "center"
				: textAlign === "right"
					? "flex-end"
					: textAlign === "justify"
						? "space-between"
						: "flex-start";

		// applyOpacityToColor is defined later in the file; build the
		// background inline so we can keep this memo self-contained.
		const bgCss =
			bg && bg !== "transparent"
				? bg.startsWith("#") && bg.length === 7 && bgAlpha < 1
					? `rgba(${parseInt(bg.slice(1, 3), 16)}, ${parseInt(bg.slice(3, 5), 16)}, ${parseInt(bg.slice(5, 7), 16)}, ${bgAlpha})`
					: bg
				: undefined;
		// Build border radius CSS from boxRadius fields.
		const borderRadiusCss = boxRadiusLinked
			? (boxRadius > 0 ? `${boxRadius}px` : undefined)
			: `${boxRadiusTL}px ${boxRadiusTR}px ${boxRadiusBR}px ${boxRadiusBL}px`;

		// Box border
		const boxBorderWidth = (details.boxBorderWidth as number) ?? 0;
		const boxBorderColor = (details.boxBorderColor as string) ?? "#ffffff";
		const borderCss = containerHandlesBg && boxBorderWidth > 0
			? `${boxBorderWidth}px solid ${boxBorderColor}`
			: undefined;

		// New box fields: fill style (solid / gradient / glass), gradient
		// stops and the drop shadow. Shared with the panel preview and the
		// export evaluation via buildCaptionBoxStyle so all three render
		// the same box. When the container does not handle the background
		// (LINE_LEVEL_MODES), the box fields are ignored here and the
		// line-level divs paint their own solid background.
		const fillType = ((details.boxStyle as string) ?? "solid") as
			| "solid"
			| "gradient"
			| "glass";
		const boxShadow2 = (details.boxShadow2 as any) ?? {
			enabled: false,
			color: "#000000",
			x: 0,
			y: 0,
			blur: 0,
		};
		const boxVisual = containerHandlesBg
			? buildCaptionBoxStyle({
					enabled: true,
					fillType,
					solidColor: bg,
					solidOpacity: bgAlpha,
					gradientColorA: (details.boxGradientColorA as string) ?? "",
					gradientColorB: (details.boxGradientColorB as string) ?? "",
					gradientAngle: (details.boxGradientAngle as number) ?? 90,
					gradientType: ((details.boxGradientType as string) ?? "linear") as
						| "linear"
						| "radial",
					padX: boxPx,
					padY: boxPy,
					radiusTL: boxRadiusTL,
					radiusTR: boxRadiusTR,
					radiusBR: boxRadiusBR,
					radiusBL: boxRadiusBL,
					blur: (details.boxBlur as number) ?? 0,
					borderWidth: boxBorderWidth,
					borderColor: boxBorderColor,
					shadow: boxShadow2,
				})
			: undefined;

		// Legacy fallback when the box is off: solid backgroundColor from
		// the legacy field, padding from containerPaddingX/Y.
		const legacyBg =
			!containerHandlesBg && bg && bg !== "transparent" ? bgCss : undefined;

		return {
			// Fit-content so the background hugs the text, but keep the
			// visual center stable when toggling the box: a fit-content box
			// inside the 100%-width AbsoluteFill would otherwise shift left
			// by (100% - fitWidth)/2. Centering via auto margins restores
			// the center for the common centered captions; left/right keep
			// natural edge alignment.
			width: containerHandlesBg ? "fit-content" : "100%",
			marginLeft:
				containerHandlesBg && textAlign === "center"
					? "auto"
					: containerHandlesBg && textAlign === "right"
						? "auto"
						: undefined,
			marginRight:
				containerHandlesBg && textAlign === "center"
					? "auto"
					: containerHandlesBg && textAlign === "left"
						? "auto"
						: undefined,
			borderRadius: boxVisual?.borderRadius ?? borderRadiusCss,
			border: boxVisual?.border ?? borderCss,
			backgroundColor: boxVisual?.backgroundColor ?? legacyBg,
			backgroundImage: boxVisual?.backgroundImage,
			boxShadow: boxVisual?.boxShadow,
			padding:
				boxVisual?.padding ??
				(paddingX > 0 || paddingY > 0
					? `${paddingY}px ${paddingX}px`
					: undefined),
			backdropFilter:
				boxVisual?.backdropFilter ??
				(backdropBlur > 0 ? `blur(${backdropBlur}px)` : undefined),
			WebkitBackdropFilter:
				boxVisual?.backdropFilter ??
				(backdropBlur > 0 ? `blur(${backdropBlur}px)` : undefined),
			display: "flex",
			flexWrap: "wrap" as const,
			justifyContent: flexJustify as any,
			// When wordSpacing is non-zero, suppress the flex gap because we
			// add it as a per-word margin in the CaptionWord component.
			gap: wordSpacingPx > 0 ? "0px" : "2px",
			lineHeight: (details.lineHeight as number) ?? 1.2,
		};
	}, [
		details.textAlign,
		details.backgroundColor,
		details.containerPaddingX,
		details.containerPaddingY,
		details.boxBackgroundEnabled,
		details.boxColor,
		details.boxOpacity,
		details.boxPaddingX,
		details.boxPaddingY,
		details.boxRadius,
		details.boxRadiusTL,
		details.boxRadiusTR,
		details.boxRadiusBL,
		details.boxRadiusBR,
		details.boxRadiusLinked,
		details.boxBorderWidth,
		details.boxBorderColor,
		details.backdropBlur,
		details.boxStyle,
		details.boxGradientType,
		details.boxGradientColorA,
		details.boxGradientColorB,
		details.boxGradientAngle,
		details.boxShadow2,
		details.boxBlur,
		details.lineHeight,
		details.wordSpacing,
		details.wordBehavior,
	]);

	// Text base styles
	const textStyle: React.CSSProperties = useMemo(() => {
		const fontFamily = (details.fontFamily as string) ?? "Inter";
		const fontWeight = (details.fontWeight as number) ?? 400;
		const fontSize = (details.fontSize as number) ?? 32;
		const textTransform = (details.textTransform as string) ?? "none";
		const fontStyle = (details.fontStyle as string) ?? "normal";
		const letterSpacing = (details.letterSpacing as string) ?? "normal";

		return {
			width: "100%",
			fontFamily,
			fontWeight,
			fontSize,
			fontStyle: fontStyle as any,
			letterSpacing,
			textDecoration: (details.textDecoration as string) ?? "none",
		};
	}, [
		details.fontFamily,
		details.fontWeight,
		details.fontSize,
		details.fontStyle,
		details.letterSpacing,
		details.textDecoration,
	]);

	// Calculate animation states for each word via the shared headless
	// evaluator (single source of truth for PREVIEW and EXPORT).
	const wordAnimations = useMemo(() => {
		return words.map((word, i) => {
			const anim = evaluateWordAnimationAtFrame(
				word.start,
				word.end,
				i,
				frame,
				fps,
				animationKey,
				perWordStaggerMs,
				animationDuration,
			);

			// Fast path: once the frame is past the entry animation end, the
			// word is settled. Reuse the frozen SETTLED_STATE singleton so the
			// React.memo on CaptionWord sees referentially stable props.
			if (frame >= anim.animEndFrame) {
				return {
					word,
					isActive: anim.isActive,
					isAppeared: anim.isAppeared,
					animationState: SETTLED_STATE,
				};
			}

			const animationState: WordAnimationState =
				anim.blur > 0
					? {
							opacity: anim.opacity,
							scale: anim.scale,
							translateX: anim.translateX,
							translateY: anim.translateY,
							filter: `blur(${anim.blur}px)`,
						}
					: {
							opacity: anim.opacity,
							scale: anim.scale,
							translateX: anim.translateX,
							translateY: anim.translateY,
						};

			return {
				word,
				isActive: anim.isActive,
				isAppeared: anim.isAppeared,
				animationState,
			};
		});
	}, [words, frame, fps, animationKey, animationDuration, perWordStaggerMs]);
	const wordSpacingPx =
		parseFloat(String(details.wordSpacing ?? "0")) || 0;

	const isStraightLayout =
		wordBehavior === undefined ||
		wordBehavior.layoutMode === undefined ||
		wordBehavior.layoutMode === "straight";
	const [straightScale, setStraightRowEl] = useStraightScale({
		enabled: isStraightLayout,
		wordAnimations,
		fps,
		wordSpacingPx,
		details,
	});

	// Handle special layout modes
	if (mode === "doubleLine" && words.length > 1) {
		const midPoint = Math.ceil(words.length / 2);
		const firstHalf = wordAnimations.slice(0, midPoint);
		const secondHalf = wordAnimations.slice(midPoint);
		const lineGap = ((details.lineGap as number) ?? 0.15) * 10;

		// Line-level background (same logic as stackedLines).
		const boxOn = details.boxBackgroundEnabled === true;
		const boxColorRaw = (details.boxColor as string) ?? "transparent";
		const boxOpacity =
			typeof details.boxOpacity === "number"
				? (details.boxOpacity as number)
				: 1;
		const lineBg =
			boxOn && boxColorRaw && boxColorRaw !== "transparent"
				? (boxColorRaw.startsWith("#") && boxColorRaw.length === 7 && boxOpacity < 1
					? `rgba(${parseInt(boxColorRaw.slice(1, 3), 16)}, ${parseInt(boxColorRaw.slice(3, 5), 16)}, ${parseInt(boxColorRaw.slice(5, 7), 16)}, ${boxOpacity})`
					: boxColorRaw)
				: ((details.backgroundColor as string) ?? "transparent");
		const linePadX = boxOn ? `${((details.boxPaddingX as number) ?? 16)}px` : "16px";
		const linePadY = boxOn ? `${((details.boxPaddingY as number) ?? 4)}px` : "4px";
		const lineRadius = boxOn
			? `${((details.boxRadius as number) ?? 8)}px`
			: "8px";
		const lineBorderWidth = boxOn ? ((details.boxBorderWidth as number) ?? 0) : 0;
		const lineBorderColor = (details.boxBorderColor as string) ?? "#ffffff";
		const lineBorder = lineBorderWidth > 0
			? `${lineBorderWidth}px solid ${lineBorderColor}`
			: undefined;

		// Sequential line highlight: dim the line that isn't currently being
		// spoken so the eye lands on the active line first, then the second.
		const firstHasActive = firstHalf.some((wa) => wa.isActive);
		const secondHasActive = secondHalf.some((wa) => wa.isActive);
		const firstHasAppeared = firstHalf.some((wa) => wa.isAppeared);
		const secondHasAppeared = secondHalf.some((wa) => wa.isAppeared);
		let firstOpacity = 0.35;
		let secondOpacity = 0.35;
		if (firstHasActive) {
			firstOpacity = 1;
		} else if (secondHasActive) {
			secondOpacity = 1;
		} else if (firstHasAppeared && !secondHasAppeared) {
			firstOpacity = 1;
		} else if (secondHasAppeared && !firstHasAppeared) {
			secondOpacity = 1;
		}

		// Line-level styles: strip background/padding from containerStyle
		// so each line can compute its own background independently.
		const { backgroundColor: _cBg, padding: _cPad, ...containerLayout } = containerStyle;

		return (
			<div
				style={{
					...containerLayout,
					flexDirection: "column",
					gap: `${lineGap}px`,
				}}
			>
				<div style={{
					...containerLayout,
					gap: "2px",
					opacity: firstOpacity,
					backgroundColor: lineBg,
					padding: `${linePadY} ${linePadX}`,
					borderRadius: lineRadius,
					border: lineBorder,
					justifyContent: justifyContentForAlign(
						resolveLineAlignment(details, firstHalf.map((_, i) => i)).align,
					),
				}}>
					{firstHalf.map((wa, i) => (
						<CaptionWord
							key={`f-${i}`}
							word={wa.word}
							wordIndex={i}
							offsetMs={0}
							fps={fps}
							details={details}
							animationState={wa.animationState}
							isActive={wa.isActive}
							isAppeared={wa.isAppeared}
							wordSpacingPx={wordSpacingPx}
							isLastInRow={i === firstHalf.length - 1}
							entryStyle={perWordEntryStyles?.[i]}
						/>
					))}
				</div>
				<div style={{
					...containerLayout,
					gap: "2px",
					opacity: secondOpacity,
					backgroundColor: lineBg,
					padding: `${linePadY} ${linePadX}`,
					borderRadius: lineRadius,
					border: lineBorder,
					justifyContent: justifyContentForAlign(
						resolveLineAlignment(details, secondHalf.map((_, i) => i + midPoint)).align,
					),
				}}>
					{secondHalf.map((wa, i) => (
						<CaptionWord
							key={`s-${i}`}
							word={wa.word}
							wordIndex={i + midPoint}
							offsetMs={0}
							fps={fps}
							details={details}
							animationState={wa.animationState}
							isActive={wa.isActive}
							isAppeared={wa.isAppeared}
							wordSpacingPx={wordSpacingPx}
							isLastInRow={i === secondHalf.length - 1}
							entryStyle={perWordEntryStyles?.[i + midPoint]}
						/>
					))}
				</div>
			</div>
		);
	}

	if (mode === "stackedLines") {
		const chunkSize = words.length > 4 ? 3 : 2;
		const lines: (typeof wordAnimations)[] = [];
		for (let i = 0; i < wordAnimations.length; i += chunkSize) {
			lines.push(wordAnimations.slice(i, i + chunkSize));
		}
		// Pill background. Read the new box fields when present, fall back
		// to the legacy backgroundColor otherwise.
		const boxOn = details.boxBackgroundEnabled === true;
		const boxColorRaw = (details.boxColor as string) ?? "transparent";
		const boxOpacity =
			typeof details.boxOpacity === "number"
				? (details.boxOpacity as number)
				: 1;
		const pillBg =
			boxOn && boxColorRaw && boxColorRaw !== "transparent"
				? (boxColorRaw.startsWith("#") && boxColorRaw.length === 7 && boxOpacity < 1
					? `rgba(${parseInt(boxColorRaw.slice(1, 3), 16)}, ${parseInt(boxColorRaw.slice(3, 5), 16)}, ${parseInt(boxColorRaw.slice(5, 7), 16)}, ${boxOpacity})`
					: boxColorRaw)
				: ((details.backgroundColor as string) ?? "rgba(0,0,0,0.6)");
		// Sequential reveal: only paint the pill background on the
		// chunk that is currently active (or already appeared). Future
		// chunks stay transparent so the highlight visibly moves from
		// one chunk to the next.
		const isChunkActive = (chunk: typeof wordAnimations) =>
			chunk.some((wa) => wa.isActive || wa.isAppeared);
		const pillRadius = boxOn
			? `${((details.boxRadius as number) ?? 999)}px`
			: "999px";
		const pillPadX = boxOn
			? `${((details.boxPaddingX as number) ?? 16)}px`
			: "16px";
		const pillPadY = boxOn
			? `${((details.boxPaddingY as number) ?? 4)}px`
			: "4px";
		const pillBorderWidth = boxOn ? ((details.boxBorderWidth as number) ?? 0) : 0;
		const pillBorderColor = (details.boxBorderColor as string) ?? "#ffffff";
		const pillBorder = pillBorderWidth > 0
			? `${pillBorderWidth}px solid ${pillBorderColor}`
			: undefined;
		// Strip background/padding from containerStyle so each line can
		// compute its own pill background independently.
		const { backgroundColor: _cBg, padding: _cPad, ...stackedLayout } = containerStyle;

		return (
			<div style={{ ...stackedLayout, flexDirection: "column", gap: "4px" }}>
				{lines.map((line, lineIndex) => (
					<div
						key={lineIndex}
						style={{
							...stackedLayout,
							backgroundColor: isChunkActive(line) ? pillBg : "transparent",
							opacity: isChunkActive(line) ? 1 : 0.35,
							borderRadius: pillRadius,
							border: pillBorder,
							padding: `${pillPadY} ${pillPadX}`,
							justifyContent: justifyContentForAlign(
								resolveLineAlignment(
									details,
									line.map((_, i) => lineIndex * chunkSize + i),
								).align,
							),
						}}
					>
						{line.map((wa, i) => (
							<CaptionWord
								key={i}
								word={wa.word}
								wordIndex={lineIndex * chunkSize + i}
								offsetMs={0}
								fps={fps}
								details={details}
								animationState={wa.animationState}
								isActive={wa.isActive}
								isAppeared={wa.isAppeared}
								wordSpacingPx={wordSpacingPx}
								isLastInRow={i === line.length - 1}
								entryStyle={perWordEntryStyles?.[lineIndex * chunkSize + i]}
							/>
						))}
					</div>
				))}
			</div>
		);
	}

	// Default: horizontal word layout. When lineBreaks is non-empty
	// we split the words into rows so newlines typed in the text box
	// become real hard line breaks in the rendered output.
	// When layoutMode is "break", compute breaks from power words.
	const lineBreaks = (() => {
		const manualBreaks = (details.lineBreaks as number[]) || [];
		const wb = details.wordBehavior as WordBehavior | undefined;
		if (wb?.layoutMode === "break" && manualBreaks.length === 0) {
			return computeBreakLineBreaks(wordAnimations.map((wa) => wa.word), wb);
		}
		return manualBreaks;
	})();
	const wordRows: { words: typeof wordAnimations; startIndex: number }[] = (() => {
		if (!lineBreaks || lineBreaks.length === 0) {
			return [{ words: wordAnimations, startIndex: 0 }];
		}
		const rows: { words: typeof wordAnimations; startIndex: number }[] = [];
		let lastIdx = 0;
		for (const breakAfter of lineBreaks) {
			rows.push({
				words: wordAnimations.slice(lastIdx, breakAfter),
				startIndex: lastIdx,
			});
			lastIdx = breakAfter;
		}
		rows.push({ words: wordAnimations.slice(lastIdx), startIndex: lastIdx });
		return rows.filter((r) => r.words.length > 0);
	})();

	// The column wrapper paints the unified box; strip the box visuals from
	// the per-row divs so the background is not painted twice (and so
	// gradient / glass / shadow do not repeat per row). Alignment is resolved
	// per row below via the evaluator's word-index -> alignment mapping.
	const {
		backgroundColor: _cBg,
		backgroundImage: _cBgImage,
		boxShadow: _cBoxShadow,
		padding: _cPad,
		border: _cBorder,
		borderRadius: _cBorderRadius,
		backdropFilter: _cBackdropFilter,
		WebkitBackdropFilter: _cWebkitBackdropFilter,
		justifyContent: _cJustify,
		...containerLayout
	} = containerStyle;

	// Whole-caption alignment for the single-row (straight) path.
	const straightJustify = justifyContentForAlign(
		resolveLineAlignment(details, wordAnimations.map((_, i) => i)).align,
	);


	return (
		<div style={textStyle}>
			{wordRows.length > 1 ? (
				<div
					style={{
						...containerStyle,
						flexDirection: "column",
						alignItems:
							((details.textAlign as string) ?? "center") === "center"
								? "center"
								: (details.textAlign as string) === "right"
									? "flex-end"
									: "flex-start",
						gap: 0,
					}}
				>
					{wordRows.map((row, rowIdx) => {
						// Splash mode: offset top/bottom rows horizontally
						const isCenterRow = wordBehavior?.layoutMode === "break"
							? row.words.some((wa) => wa.word.is_power || wa.word.is_keyword)
							: false;
						const isSplash = wordBehavior?.breakMode === "splash";
						const splashOffset = isSplash && !isCenterRow
							? (rowIdx === 0 ? -8 : 8)
							: 0;
						// Break layout: the power-word (center) row keeps the full base font
						// size; the surrounding rows are scaled down so the caption reads
						// as a small / BIG / small stack of lines (Kalakar / Glow / Shadow).
						const baseFontSize = (details.fontSize as number | undefined) ?? 32;
						const breakRowScale =
							typeof (wordBehavior as any)?.breakRowScale === "number"
								? ((wordBehavior as any).breakRowScale as number)
								: 0.6;
						const rowFontSize = isCenterRow
							? baseFontSize
							: Math.max(10, Math.round(baseFontSize * breakRowScale));

						const rowJustify = justifyContentForAlign(
							resolveLineAlignment(
								details,
								row.words.map((_, i) => row.startIndex + i),
							).align,
						);

						return (
							<div
								key={rowIdx}
								style={{
									...containerLayout,
									flexDirection: "row",
									width: "100%",
									gap: wordSpacingPx > 0 ? "0px" : "2px",
									justifyContent: rowJustify,
									transform: splashOffset !== 0 ? `translateX(${splashOffset}px)` : undefined,
								}}
							>
								{row.words.map((wa, i) => {
									const wordIndex = row.startIndex + i;
									return (
										<CaptionWord
											key={`${rowIdx}-${wordIndex}`}
											word={wa.word}
											wordIndex={wordIndex}
											offsetMs={0}
											fps={fps}
											details={details}
											animationState={wa.animationState}
											isActive={wa.isActive}
											isAppeared={wa.isAppeared}
											wordSpacingPx={wordSpacingPx}
											isLastInRow={i === row.words.length - 1}
											rowFontSize={rowFontSize}
											entryStyle={perWordEntryStyles?.[wordIndex]}
											/>
									);
								})}
							</div>
						);
					})}
				</div>
			) : (
				<div style={containerStyle}>
					<div
						 ref={setStraightRowEl}
						 style={{
							 display: "inline-flex",
							 flexDirection: "row",
							 flexWrap: "nowrap",
							 whiteSpace: "nowrap",
							 alignItems: "baseline",
							 justifyContent: straightJustify,
							 gap: (containerStyle.gap as any) ?? "2px",
							 transform:
								 isStraightLayout && straightScale !== 1
								 ? `scale(${straightScale})`
								 : undefined,
								 transformOrigin: "center center",
						 }}
					>
					{wordAnimations.map((wa, i) => (
						<CaptionWord
							key={i}
							word={wa.word}
							wordIndex={i}
							offsetMs={0}
							fps={fps}
							details={details}
							animationState={wa.animationState}
							isActive={wa.isActive}
							isAppeared={wa.isAppeared}
							wordSpacingPx={wordSpacingPx}
							isLastInRow={i === wordAnimations.length - 1}
							entryStyle={perWordEntryStyles?.[i]}
						/>
					))}
					</div>
				</div>
			)}
		</div>
	);
};

export default CaptionWordRenderer;

