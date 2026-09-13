"use client";

import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { calculateTextStyles } from "../player/styles";
import { normalizeEffectLayers } from "./utils/per-word-effects";
import {
	justifyContentForAlign,
	resolveLineAlignment,
} from "../render/shared/caption-layout";
import { buildCaptionBoxStyle } from "../render/shared/caption-box-style";

interface WordData {
	word: string;
	start: number;
	end: number;
	is_power?: boolean;
	is_keyword?: boolean;
}

export interface Selection {
	type: "caption" | "line" | "word" | "multi-word";
	wordIndices: number[];
	lineIndex?: number;
}

interface CaptionPreviewProps {
	clipId: string;
	details: Record<string, any>;
	selection: Selection;
	onSelectionChange: (selection: Selection) => void;
}

function hexToRgba(color: string, opacity: number): string {
	if (!color) return "transparent";
	const o = Math.max(0, Math.min(1, Number(opacity)));
	if (color.startsWith("#")) {
		const hex = color.slice(1);
		const expanded =
			hex.length === 3
				? hex.split("").map((c) => c + c).join("")
				: hex;
		if (expanded.length !== 6) return color;
		const r = parseInt(expanded.slice(0, 2), 16);
		const g = parseInt(expanded.slice(2, 4), 16);
		const b = parseInt(expanded.slice(4, 6), 16);
		return `rgba(${r}, ${g}, ${b}, ${o})`;
	}
	return color;
}

export default function CaptionPreview({
	details,
	selection,
	onSelectionChange,
}: CaptionPreviewProps) {
	const containerRef = useRef<HTMLDivElement>(null);
	const textRef = useRef<HTMLDivElement>(null);
	const [containerWidth, setContainerWidth] = useState(0);

	const text = (details.text as string) ?? "";
	const words = (details.words as WordData[]) ?? [];
	const lineBreaks = (details.lineBreaks as number[]) ?? [];
	const captionContainerWidth = (details.width as number) ?? 800;
	const fontSize = (details.fontSize as number) ?? 64;
	const lineHeightStr = String(details.lineHeight ?? "1.2");
	const lineHeight =
		lineHeightStr === "normal"
			? 1.2
			: Number.parseFloat(lineHeightStr) || 1.2;
	const wordSpacingPx =
		parseFloat(String(details.wordSpacing ?? "0")) || 0;

	useEffect(() => {
		if (!containerRef.current) return;
		const observer = new ResizeObserver((entries) => {
			for (const entry of entries) {
				setContainerWidth(entry.contentRect.width);
			}
		});
		observer.observe(containerRef.current);
		return () => observer.disconnect();
	}, []);

	// Preview scale: keep Y consistent between single-word and multi-word.
	// Use a fixed 800px reference so "Caption" (default, no words) and
	// "Caption " (with trailing space, now words.length>0) share the same
	// scale and Y-padding. Do not use details.width which is small for
	// single-word auto-captions and made scale=1 → Y too tall.
	const PREVIEW_CAPTION_WIDTH = 800;
	const scale = containerWidth === 0 ? 1 : Math.min(1, containerWidth / PREVIEW_CAPTION_WIDTH);
	const scaledFontSize = Math.round(fontSize * scale);
	const scaledLineHeight = Math.round(scaledFontSize * lineHeight);

	const textStyle = calculateTextStyles(details);

	const perWordColors =
		(details.wordColors as Record<number, string> | undefined) ?? {};
	const perWordWeights =
		(details.wordWeights as Record<number, string> | undefined) ?? {};
	const perWordSizes =
		(details.wordSizes as Record<number, number> | undefined) ?? {};
	const perWordRotations =
		(details.wordRotations as Record<number, number> | undefined) ?? {};
	const perWordFontStyles =
		(details.wordFontStyles as Record<number, string> | undefined) ?? {};
	const perWordTextTransforms =
		(details.wordTextTransforms as Record<number, string> | undefined) ?? {};
	const perWordDecorations =
		(details.wordDecorations as Record<number, string> | undefined) ?? {};
	const perWordFontFamilies =
		(details.wordFontFamilies as Record<number, string> | undefined) ?? {};
	const perWordLetterSpacings =
		(details.wordLetterSpacings as Record<number, string> | undefined) ?? {};
	const perWordOpacities =
		(details.wordOpacities as Record<number, number> | undefined) ?? {};
	const perWordShadows =
		(details.wordShadows as Record<number, any> | undefined) ?? {};
	const perWordGlows =
		(details.wordGlows as Record<number, any> | undefined) ?? {};
	const perWordStrokes =
		(details.wordStrokes as Record<number, any> | undefined) ?? {};
	const perWordOutlines =
		(details.wordOutlines as Record<number, any> | undefined) ?? {};
	const perWordGradients =
		(details.wordGradients as Record<number, any> | undefined) ?? {};
	const perWordBackgrounds =
		(details.wordBackgrounds as Record<number, Record<string, any>> | undefined) ?? {};

	const hasPerWordGradients = Object.keys(perWordGradients).length > 0;
	const effectiveTextStyle = (() => {
		let s: Record<string, unknown> = { ...textStyle } as Record<string, unknown>;
		if (hasPerWordGradients) {
			s.backgroundImage = undefined;
			s.backgroundClip = undefined;
			s.WebkitBackgroundClip = undefined;
			s.WebkitTextFillColor = undefined;
		}
		return s as typeof textStyle;
	})();

	// Refault: a freshly added caption has text:"Caption" but no words array.
	// The fallback branch (max-width:600, display:block) was visually different
	// from the wordRows branch (max-width:100%, display:flex) — so single-word
	// looked "long in Y, left-shifted, radius 2" while adding a space (which
	// populated words) switched to the correct flex path. Unify by deriving a
	// single synthetic word from text when words is empty.
	const effectiveWords: WordData[] = (() => {
		if (words.length > 0) return words;
		const t = (text || "").trim();
		if (!t) return [];
		// Split on whitespace to support "caption " -> ["caption"] (trimmed) but
		// still ensures we enter the wordRows path so box Y/padding/curvature
		// match the multi-word case and the main preview.
		const first = t.split(/\s+/)[0];
		if (!first) return [];
		return [{ word: first, start: 0, end: 1000 }];
	})();
	const wordRows: { words: WordData[]; startIndex: number }[] = (() => {
		const src = effectiveWords;
		if (!lineBreaks || lineBreaks.length === 0) {
			return [{ words: src, startIndex: 0 }];
		}
		const rows: { words: WordData[]; startIndex: number }[] = [];
		let lastIdx = 0;
		for (const breakAfter of lineBreaks) {
			rows.push({
				words: src.slice(lastIdx, breakAfter),
				startIndex: lastIdx,
			});
			lastIdx = breakAfter;
		}
		rows.push({ words: src.slice(lastIdx), startIndex: lastIdx });
		return rows.filter((r) => r.words.length > 0);
	})();

	const findWordIndex = (target: EventTarget | null): number | null => {
		if (!target || !(target as HTMLElement).closest) return null;
		const el = (target as HTMLElement).closest("[data-word-index]");
		if (!el) return null;
		const idx = Number((el as HTMLElement).dataset.wordIndex);
		return Number.isNaN(idx) ? null : idx;
	};

	const handleTextClick = useCallback(
		(e: React.MouseEvent) => {
			const lineGutter = (e.target as HTMLElement).closest<HTMLElement>("[data-line-index]");
			if (lineGutter) {
				const rowIdx = Number(lineGutter.dataset.lineIndex);
				if (!Number.isNaN(rowIdx)) {
					const rowWordIndices = wordRows[rowIdx]
						? wordRows[rowIdx].words.map((_, i) => wordRows[rowIdx].startIndex + i)
						: [];
					if (rowWordIndices.length > 0) {
						onSelectionChange({
							type: "line",
							wordIndices: rowWordIndices,
							lineIndex: rowIdx,
						});
					}
				}
				return;
			}
			const wordIdx = findWordIndex(e.target);
			if (wordIdx !== null) {
				if (e.shiftKey) {
					const has = selection.wordIndices.includes(wordIdx);
					const next = has
						? selection.wordIndices.filter((i) => i !== wordIdx)
						: [...selection.wordIndices, wordIdx].sort((a, b) => a - b);
					if (next.length === 0) {
						onSelectionChange({ type: "caption", wordIndices: [] });
						return;
					}
					onSelectionChange({
						type: next.length > 1 ? "multi-word" : "word",
						wordIndices: next,
					});
				} else {
					onSelectionChange({
						type: "word",
						wordIndices: [wordIdx],
					});
				}
			} else {
				onSelectionChange({ type: "caption", wordIndices: [] });
			}
		},
		[selection.wordIndices, onSelectionChange, wordRows],
	);

	const useBoxBackground = Boolean(details.boxBackgroundEnabled);
	const boxColor = (details.boxColor as string) ?? "#000000";
	// Defaults MUST mirror the player renderer (caption-word-renderer.tsx:
	// boxOpacity ?? 1, boxPaddingY ?? 8) — the mini preview previously used
	// 0.8 / 16, showing double Y padding for the same clip.
	const boxOpacity =
		details.boxOpacity !== undefined ? Number(details.boxOpacity) : 1;
	const boxPadX = (details.boxPaddingX as number) ?? 16;
	const boxPadY = (details.boxPaddingY as number) ?? 8;
	const boxRadius = (details.boxRadius as number) ?? 8;
	const boxRadiusTL = (details.boxRadiusTL as number) ?? boxRadius;
	const boxRadiusTR = (details.boxRadiusTR as number) ?? boxRadius;
	const boxRadiusBL = (details.boxRadiusBL as number) ?? boxRadius;
	const boxRadiusBR = (details.boxRadiusBR as number) ?? boxRadius;
	const boxBlur = (details.boxBlur as number) ?? 0;
	const boxBorderWidth = (details.boxBorderWidth as number) ?? 0;
	const boxBorderColor = (details.boxBorderColor as string) ?? "#ffffff";
	const boxFillType = (details.boxStyle as string) ?? "solid";
	const boxGradientColorA = (details.boxGradientColorA as string) ?? "#ffffff";
	const boxGradientColorB = (details.boxGradientColorB as string) ?? "#c4b5fd";
	const boxGradientAngle = (details.boxGradientAngle as number) ?? 90;
	const boxGradientType = (details.boxGradientType as string) ?? "linear";
	const boxShadow = details.boxShadow2 as
		| { enabled?: boolean; color?: string; x?: number; y?: number; blur?: number; opacity?: number }
		| undefined;

	const boxStyle: React.CSSProperties | undefined = buildCaptionBoxStyle({
		enabled: useBoxBackground,
		fillType: boxFillType as "solid" | "gradient" | "glass",
		solidColor: boxColor,
		solidOpacity: boxOpacity,
		gradientColorA: boxGradientColorA,
		gradientColorB: boxGradientColorB,
		gradientAngle: boxGradientAngle,
		gradientType: boxGradientType as "linear" | "radial",
		padX: boxPadX,
		padY: boxPadY,
		radiusTL: boxRadiusTL,
		radiusTR: boxRadiusTR,
		radiusBR: boxRadiusBR,
		radiusBL: boxRadiusBL,
		blur: boxBlur,
		borderWidth: boxBorderWidth,
		borderColor: boxBorderColor,
		shadow: boxShadow,
		scale,
	}) as React.CSSProperties | undefined;

	// Line-level modes paint per-row pills in the player renderer and the
	// container carries NO background/padding there
	// (caption-word-renderer.tsx LINE_LEVEL_MODES). Spreading the full box
	// style unconditionally stacked container + pill padding and was the main
	// source of the mini preview's inflated Y padding.
	const behaviorMode = (details.wordBehavior as { mode?: string } | undefined)?.mode ?? "plain";
	const isLineLevelMode = behaviorMode === "stackedLines" || behaviorMode === "doubleLine";
	const containerBoxStyle: React.CSSProperties | undefined = isLineLevelMode
		? ({
				borderRadius: boxStyle?.borderRadius,
				boxShadow: boxStyle?.boxShadow,
			} as React.CSSProperties)
		: boxStyle;

	const buildWordTextShadow = (wordIndex: number): string | undefined => {
		const shadows: string[] = [];
		const wordShadow = perWordShadows[wordIndex];
		const wordGlow = perWordGlows[wordIndex];
		const hasPerWordEffect = wordShadow !== undefined || wordGlow !== undefined;

		if (wordShadow) {
			const layers = normalizeEffectLayers(wordShadow);
			for (const l of layers) {
				if (l?.enabled === false) continue;
				const color = hexToRgba(l?.color ?? "#000000", l?.opacity ?? 0.5);
				shadows.push(`${l?.x ?? 0}px ${l?.y ?? 0}px ${l?.blur ?? 0}px ${color}`);
			}
		}
		if (wordGlow) {
			const layers = normalizeEffectLayers(wordGlow);
			for (const l of layers) {
				if (l?.enabled === false) continue;
				const intensity = l?.intensity ?? 1;
				const radius = l?.blur ?? 18;
				const spread = l?.spread ?? 0;
				const color = hexToRgba(l?.color ?? "#FFFFFF", l?.opacity ?? 1);
				// Same clamp + spread + ×0.4 stack as the player renderer.
				const r = Math.min(radius, 14) * intensity + spread;
				shadows.push(
					`0 0 ${r}px ${color}, 0 0 ${r * 0.4}px ${color}`,
				);
			}
		}
		if (!hasPerWordEffect) {
			const effects = details.effects as any;
			if (effects?.shadow?.enabled) {
				for (const l of effects.shadow.layers ?? []) {
					if (l.enabled === false) continue;
					const color = hexToRgba(l.color ?? "#000000", l.opacity ?? 0.5);
					shadows.push(`${l.x ?? 0}px ${l.y ?? 0}px ${l.blur ?? 0}px ${color}`);
				}
			}
			if (effects?.glow?.enabled) {
				for (const l of effects.glow.layers ?? []) {
					if (l.enabled === false) continue;
					const intensity = l.intensity ?? 1;
					const r =
						Math.min(l.blur ?? 18, 14) * intensity + (l.spread ?? 0);
					const color = hexToRgba(l.color ?? "#FFFFFF", l.opacity ?? 1);
					shadows.push(
						`0 0 ${r}px ${color}, 0 0 ${r * 0.4}px ${color}`,
					);
				}
			}
		}
		return shadows.length > 0 ? shadows.join(", ") : undefined;
	};

	const buildWordStroke = (wordIndex: number): { width: number; color: string } | undefined => {
		const wordStroke = perWordStrokes[wordIndex];
		if (wordStroke) {
			const layers = normalizeEffectLayers(wordStroke);
			for (const l of layers) {
				if (l?.enabled === false) continue;
				return { width: l?.width ?? 2, color: hexToRgba(l?.color ?? "#000000", l?.opacity ?? 1) };
			}
		}
		const effects = details.effects as any;
		if (effects?.stroke?.enabled) {
			for (const l of effects.stroke.layers ?? []) {
				if (l.enabled === false) continue;
				return { width: l.width ?? 2, color: hexToRgba(l.color ?? "#000000", l.opacity ?? 1) };
			}
		}
		return undefined;
	};

	const buildWordOutline = (wordIndex: number): { width: number; color: string } | undefined => {
		const wordOutline = perWordOutlines[wordIndex];
		if (wordOutline) {
			const layers = normalizeEffectLayers(wordOutline);
			for (const l of layers) {
				if (l?.enabled === false) continue;
				return { width: l?.width ?? 2, color: hexToRgba(l?.color ?? "#000000", l?.opacity ?? 1) };
			}
		}
		const effects = details.effects as any;
		if (effects?.outline?.enabled) {
			for (const l of effects.outline.layers ?? []) {
				if (l.enabled === false) continue;
				return { width: l.width ?? 2, color: hexToRgba(l.color ?? "#000000", l.opacity ?? 1) };
			}
		}
		return undefined;
	};

	const isCaptionSelected = selection.type === "caption" && selection.wordIndices.length === 0;

	// Box-aware height: use effectiveWords so single-word "Caption" (words=[]
	// but text="Caption") is treated as 1 word, not 0. The fallback vs
	// wordRows split made single-word Y look "too long" because the fallback's
	// 600px max-width and block display gave a different box height than the
	// flex wordRows path. Unifying via effectiveWords keeps Y identical for
	// "Caption" and "Caption " (2 words) and matches the main preview.
	const roundedPadYForHeight = useBoxBackground
		? (scale === 1 ? boxPadY : Math.max(1, Math.round(boxPadY * scale)))
		: 0;
	const roundedBorderForHeight = useBoxBackground ? boxBorderWidth : 0;
	const isLineLevel = (details.wordBehavior as { mode?: string } | undefined)?.mode === "stackedLines" || (details.wordBehavior as { mode?: string } | undefined)?.mode === "doubleLine";
	const wordsForHeight = effectiveWords.length === 0 ? 1 : effectiveWords.length;
	const estimatedRowsForHeight = Math.max(
		1,
		Math.ceil(wordsForHeight / Math.max(1, Math.floor(800 / Math.max(1, scaledFontSize * 5)))),
	);
	const contentNeededHeight =
		estimatedRowsForHeight * scaledLineHeight +
		(isLineLevel ? 0 : 2 * roundedPadYForHeight + 2 * roundedBorderForHeight) +
		24; // outer 12px padding each side
	const panelMinHeight = Math.max(120, Math.min(200, contentNeededHeight));

	// Fit-to-panel zoom for width overflow: single-word captions with small
	// details.width keep scale=1, so a large word + box can exceed panel
	// width. Measure and uniformly scale down only when needed. Height is
	// now handled by the panel growing via flex (no absolute overlay), so
	// Y-overflow is fixed by allowing growth, not by scaling.
	const [fitScale, setFitScale] = useState(1);
	useLayoutEffect(() => {
		const el = textRef.current;
		const container = containerRef.current;
		if (!el || !container) return;
		const measure = () => {
			const availW = container.clientWidth - 24;
			if (availW <= 0) return;
			let maxWordW = 0;
			el.querySelectorAll<HTMLElement>("[data-word-index]").forEach((s) => {
				maxWordW = Math.max(maxWordW, s.offsetWidth);
			});
			const neededW = Math.max(el.scrollWidth, maxWordW + 16);
			if (neededW <= 0) return;
			const s = Math.min(1, availW / neededW);
			setFitScale((prev) => (Math.abs(prev - s) > 0.001 ? s : prev));
		};
		measure();
		const ro = new ResizeObserver(measure);
		ro.observe(el);
		ro.observe(container);
		if (typeof document !== "undefined" && "fonts" in document) {
			document.fonts.ready.then(measure).catch(() => {});
		}
		return () => ro.disconnect();
	}, [effectiveWords, details, scaledFontSize, scaledLineHeight, containerWidth, useBoxBackground, boxPadX, boxPadY, boxBorderWidth]);

		return (
		<div
			ref={containerRef}
			className="relative w-full rounded flex items-center justify-center"
			style={{
				minHeight: panelMinHeight,
				padding: "12px",
				backgroundColor: "#171a21",
			}}
			tabIndex={0}
			onKeyDown={(e) => {
				if (e.key === "Escape") {
					onSelectionChange({ type: "caption", wordIndices: [] });
				}
			}}
		>
				{effectiveWords.length > 0 ? (
				<div
					ref={textRef}
					onClick={handleTextClick}
					style={{
						...effectiveTextStyle,
						...containerBoxStyle,
						fontSize: scaledFontSize,
						lineHeight: scaledLineHeight,
						textAlign: (effectiveTextStyle.textAlign as any) ?? "center",
						// The shared text styles carry an UNSCALED max-width
						// (600px) from calculateTextStyles — inside the narrow
						// panel that pushed the boxed caption outside the
						// preview viewport. Constrain to the panel width.
						maxWidth: "100%",
						overflowWrap: "break-word",
						pointerEvents: "auto",
						userSelect: "none",
						display: "flex",
						flexDirection: "column",
						gap: 0,
						outline: isCaptionSelected ? "2px solid #4ea1ff" : undefined,
						borderRadius: isCaptionSelected ? "6px" : undefined,
						alignItems:
							(effectiveTextStyle.textAlign ?? "center") === "center"
								? "center"
								: (effectiveTextStyle.textAlign ?? "center") === "right"
									? "flex-end"
									: "flex-start",
						// Zoom-to-fit: uniformly shrink the whole rendered block
						// (font, box padding, stroke/outline, gutter) so a large
						// single-word caption with a background box / outline
						// stays fully visible inside the panel. transformOrigin
						// center keeps the block centered while shrinking.
						transform: fitScale < 1 ? `scale(${fitScale})` : undefined,
						transformOrigin: "center center",
					}}
					>
						{wordRows.map((row, rowIdx) => {
							const rowWordIndices = row.words.map(
								(_, i) => row.startIndex + i,
							);
							return (
								<div
									key={rowIdx}
									style={{
										display: "flex",
										flexDirection: "row",
										flexWrap: "wrap",
										alignItems: "center",
										gap: wordSpacingPx > 0 ? "0px" : "2px",
										justifyContent: justifyContentForAlign(
											resolveLineAlignment(details, rowWordIndices).align,
										),
										width: "100%",
										position: "relative",
									}}
								>
									<button
										type="button"
										data-line-index={rowIdx}
										aria-label={`Select line ${rowIdx + 1}`}
										className="cursor-pointer bg-transparent border-l-2 border-transparent hover:border-white/20"
										style={{
											position: "absolute",
											left: "-20px",
											top: 0,
											bottom: 0,
											width: "16px",
											padding: "0 4px",
										}}
									/>
									{row.words.map((w, i) => {
										const wordIndex = row.startIndex + i;
										const isSelected = selection.wordIndices.includes(wordIndex);
										const isLastInRow = i === row.words.length - 1;

										const wordTextShadow = buildWordTextShadow(wordIndex);
										const wordStroke = buildWordStroke(wordIndex);
										const wordOutline = buildWordOutline(wordIndex);

									// Resolve gradient for this word
									const perWordGrad = perWordGradients[wordIndex];
									const globalGrad = details.textGradient as
										| { enabled?: boolean; type?: string; colorA?: string; colorB?: string; angle?: number; gradient?: string }
										| undefined;
									const resolvedGrad = perWordGrad ?? (globalGrad?.enabled ? globalGrad : undefined);
									const gradientBg =
										resolvedGrad?.gradient ||
										(resolvedGrad?.type === "radial"
											? `radial-gradient(circle, ${resolvedGrad.colorA || "#ffffff"}, ${resolvedGrad.colorB || "#c4b5fd"})`
											: `linear-gradient(${resolvedGrad?.angle ?? 90}deg, ${resolvedGrad?.colorA || "#ffffff"}, ${resolvedGrad?.colorB || "#c4b5fd"})`);

									const wordStyle: React.CSSProperties = {
										display: "inline-block",
										flex: "0 0 auto",
										lineHeight: "normal",
										color: resolvedGrad ? "transparent" : (perWordColors[wordIndex] ?? details.color ?? "#ffffff"),
										fontWeight: perWordWeights[wordIndex] ?? undefined,
										fontStyle: perWordFontStyles[wordIndex] ?? undefined,
										textDecoration: perWordDecorations[wordIndex] ?? undefined,
										textTransform: perWordTextTransforms[wordIndex] ?? undefined,
										fontFamily: perWordFontFamilies[wordIndex] ?? undefined,
											letterSpacing: perWordLetterSpacings[wordIndex] ?? undefined,
											opacity: perWordOpacities[wordIndex] ?? undefined,
											fontSize: perWordSizes[wordIndex]
												? `${perWordSizes[wordIndex] * scale}px`
												: undefined,
											transform: perWordRotations[wordIndex]
												? `rotate(${perWordRotations[wordIndex]}deg)`
												: undefined,
											textShadow: wordTextShadow,
											WebkitTextStroke: wordStroke
												? `${wordStroke.width * scale}px ${wordStroke.color}`
												: undefined,
											paintOrder: wordStroke ? ("stroke fill" as any) : undefined,
									padding: `${Math.max(1, Math.round(1 * scale))}px ${Math.max(2, Math.round(2 * scale))}px`,
									border: isSelected ? "1px solid #4ea1ff" : "1px solid transparent",
									borderRadius: "4px",
											cursor: "pointer",
											...(() => {
									const wbg = perWordBackgrounds[wordIndex];
											if (wbg?.boxBackgroundEnabled) {
													const wFillType = (wbg.boxStyle as string) ?? "solid";
													const c = wbg.boxColor ?? "#000000";
													const o = wbg.boxOpacity ?? 1;
													const bs = wbg.boxShadow2;
													const bsCss = bs?.enabled
														? `${bs.x ?? 0}px ${bs.y ?? 0}px ${bs.blur ?? 0}px ${bs.color ?? "#000000"}`
														: undefined;
													const wGradBg = wFillType === "gradient"
														? wbg.boxGradientType === "radial"
															? `radial-gradient(circle, ${wbg.boxGradientColorA ?? "#ffffff"}, ${wbg.boxGradientColorB ?? "#c4b5fd"})`
															: `linear-gradient(${wbg.boxGradientAngle ?? 90}deg, ${wbg.boxGradientColorA ?? "#ffffff"}, ${wbg.boxGradientColorB ?? "#c4b5fd"})`
														: undefined;
													return {
														backgroundColor: wFillType === "glass"
															? `rgba(255, 255, 255, ${o * 0.15})`
															: wFillType === "gradient"
																? undefined
																: hexToRgba(c, o),
														backgroundImage: wGradBg,
														padding: `${(wbg.boxPaddingY ?? 4) * scale}px ${(wbg.boxPaddingX ?? 8) * scale}px`,
														borderRadius: `${(wbg.boxRadiusTL ?? wbg.boxRadius ?? 4) * scale}px ${(wbg.boxRadiusTR ?? wbg.boxRadius ?? 4) * scale}px ${(wbg.boxRadiusBR ?? wbg.boxRadius ?? 4) * scale}px ${(wbg.boxRadiusBL ?? wbg.boxRadius ?? 4) * scale}px`,
														border: wbg.boxBorderWidth > 0
															? `${wbg.boxBorderWidth}px solid ${wbg.boxBorderColor ?? "#ffffff"}`
															: undefined,
														boxShadow: bsCss,
														backdropFilter: wbg.boxBlur > 0 || wFillType === "glass"
															? `blur(${wFillType === "glass" ? Math.max(wbg.boxBlur ?? 0, 12) : wbg.boxBlur}px)`
															: undefined,
														WebkitBackdropFilter: wbg.boxBlur > 0 || wFillType === "glass"
															? `blur(${wFillType === "glass" ? Math.max(wbg.boxBlur ?? 0, 12) : wbg.boxBlur}px)`
															: undefined,
													};
												}
												return {};
											})(),
											backgroundImage: resolvedGrad ? gradientBg : undefined,
											backgroundClip: resolvedGrad ? "text" : undefined,
											WebkitBackgroundClip: resolvedGrad ? "text" : undefined,
										};

										if (wordOutline) {
											const outlineStyle: React.CSSProperties = {
												WebkitTextStroke: `${wordOutline.width * scale}px ${wordOutline.color}`,
												paintOrder: "stroke fill",
												color: "transparent",
											};
											return (
												<span
													key={wordIndex}
													data-word-index={wordIndex}
													data-row-index={rowIdx}
													onClick={(e) => {
														e.stopPropagation();
														const has = selection.wordIndices.includes(wordIndex);
														if (e.shiftKey) {
															const next = has
																? selection.wordIndices.filter((i) => i !== wordIndex)
																: [...selection.wordIndices, wordIndex].sort((a, b) => a - b);
															if (next.length === 0) onSelectionChange({ type: "caption", wordIndices: [] });
															else onSelectionChange({ type: next.length > 1 ? "multi-word" : "word", wordIndices: next });
														} else {
															onSelectionChange({ type: "word", wordIndices: [wordIndex] });
														}
													}}
													style={{ ...outlineStyle, cursor: "pointer", pointerEvents: "auto" }}
												>
													<span
														data-word-index={wordIndex}
														data-row-index={rowIdx}
														style={{ ...wordStyle, pointerEvents: "auto" }}
													>
														{w.word}
													</span>
												</span>
											);
										}

										return (
											<span
												key={wordIndex}
												data-word-index={wordIndex}
												data-row-index={rowIdx}
												onClick={(e) => {
													e.stopPropagation();
													const has = selection.wordIndices.includes(wordIndex);
													if (e.shiftKey) {
														const next = has
															? selection.wordIndices.filter((i) => i !== wordIndex)
															: [...selection.wordIndices, wordIndex].sort((a, b) => a - b);
														if (next.length === 0) onSelectionChange({ type: "caption", wordIndices: [] });
														else onSelectionChange({ type: next.length > 1 ? "multi-word" : "word", wordIndices: next });
													} else {
														onSelectionChange({ type: "word", wordIndices: [wordIndex] });
													}
												}}
												style={{ ...wordStyle, cursor: "pointer", pointerEvents: "auto" }}
											>
												{w.word}
											</span>
										);
									})}
								</div>
							);
						})}
					</div>
				) : (
					<div
						style={{
							...effectiveTextStyle,
							...containerBoxStyle,
							fontSize: scaledFontSize,
							lineHeight: scaledLineHeight,
							maxWidth: "100%",
							overflowWrap: "break-word",
							display: "flex",
							flexDirection: "column",
							gap: 0,
							alignItems:
								(effectiveTextStyle.textAlign ?? "center") === "center"
									? "center"
									: (effectiveTextStyle.textAlign ?? "center") === "right"
										? "flex-end"
										: "flex-start",
							transform: fitScale < 1 ? `scale(${fitScale})` : undefined,
							transformOrigin: "center center",
						}}
						className="text-zinc-400"
					>
						{text || "Caption preview"}
					</div>
				)}
		</div>
	);
}
