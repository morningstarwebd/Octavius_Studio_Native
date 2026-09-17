import type { ICaption } from "@/features/editor/types";
import React, { useMemo } from "react";
import { getAnimationOverlayStyle } from "../animated/AnimationOverlay";
import { BaseSequence, SequenceItemOptions } from "../base-sequence";
import { calculateTextStyles } from "../styles";
import CaptionWordRenderer from "./caption-word-renderer";

export default function Caption({
	item,
	options,
}: {
	item: ICaption;
	options: SequenceItemOptions;
}) {
	const { details } = item;

	const text = details.text as string;
	const hasText = Boolean(text);

	const words = details.words as
		| Array<{
				word: string;
				start: number;
				end: number;
				is_keyword?: boolean;
				is_power?: boolean;
		  }>
		| undefined;

	// Frame-based animation: use raw playheadMs for 60fps smoothness.
	const playheadMs = options.playheadMs ?? ((options.frame ?? 0) / (options.fps || 30)) * 1000;
	const animationStyle = getAnimationOverlayStyle(item, playheadMs);

	// Per-word entrance animation: when animatedWordIndices is set,
	// apply animation styles to individual words instead of the wrapper.
	const animatedWordIndices = details.animatedWordIndices as number[] | undefined;
	const usePerWordAnimation = animatedWordIndices !== undefined && animatedWordIndices.length > 0;

	const perWordEntryStyles = useMemo(() => {
		if (!usePerWordAnimation) return undefined;
		const styles: Record<number, React.CSSProperties> = {};
		for (const idx of animatedWordIndices!) {
			styles[idx] = animationStyle;
		}
		return styles;
	}, [usePerWordAnimation, animatedWordIndices, animationStyle]);

	// Early return AFTER all hooks — React Rules of Hooks satisfied
	if (!hasText) return null;

	const activeAnim = (details as any)?.animations?.in?.name ?? (details as any)?.animations?.loop?.name ?? "";
	const entryKey = `${item.id}-${activeAnim}`;

	if (words && words.length > 0) {
		// When the box background is on the container becomes `fit-content`
		// (caption-word-renderer.tsx width switch) and this wrapper's
		// alignment decides where it sits. Hard-coding center made any
		// left/right alignment collapse back to center as soon as a box was
		// added — the "caption jumps back to default position" bug. Derive
		// the horizontal alignment from details.textAlign instead.
		const textAlign = (details.textAlign as string) ?? "center";
		const justify =
			textAlign === "left"
				? "flex-start"
				: textAlign === "right"
					? "flex-end"
					: "center";
		const children = (
			<div
				key={entryKey}
				id={`caption-${item.id}`}
				style={{
					position: "relative",
					width: "100%",
					height: "100%",
					display: "flex",
					alignItems: "center",
					justifyContent: justify,
					...(usePerWordAnimation ? undefined : animationStyle),
				}}
			>
				<CaptionWordRenderer
					words={words}
					details={details}
					perWordEntryStyles={perWordEntryStyles}
				/>
			</div>
		);

		return BaseSequence({ item, options, children });
	}

	// Fallback: plain text rendering
	let outlineWidth = 0;
	let outlineColor: string | undefined;
	const effects = (details as any).effects as
		| { outline?: { enabled: boolean; layers: Array<{ width: number; color: string; enabled?: boolean }> } }
		| undefined;
	if (effects?.outline?.enabled) {
		for (const l of effects.outline.layers ?? []) {
			if (l.enabled === false) continue;
			outlineWidth = l.width;
			outlineColor = l.color;
			break;
		}
	}
	const fallbackInner = (
		<div
			key={entryKey}
			id={`caption-${item.id}`}
			style={{
				...calculateTextStyles(details),
				...animationStyle,
			}}
		>
			{text}
		</div>
	);
	const children =
		outlineWidth > 0 && outlineColor
			? (
					<span
						style={{
							WebkitTextStroke: `${outlineWidth}px ${outlineColor}`,
							paintOrder: "stroke fill",
							color: "transparent",
						}}
						aria-hidden
					>
						{fallbackInner}
					</span>
				)
			: fallbackInner;

	return BaseSequence({ item, options, children });
}
