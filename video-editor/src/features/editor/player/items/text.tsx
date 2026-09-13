import type { IText } from "@/features/editor/types";
import { useMemo } from "react";
import { getAnimationOverlayStyle } from "../animated/AnimationOverlay";
import {
	resolveGalleryAnimation,
	computeFrameBasedStyle,
} from "../animated/css-keyframes";
import { HandwritingText } from "../animated/HandwritingText";
import { BaseSequence, SequenceItemOptions } from "../base-sequence";
import MotionText from "../motion-text";
import { calculateContainerStyles, calculateTextStyles } from "../styles";

export default function Text({
	item,
	options,
}: {
	item: IText;
	options: SequenceItemOptions;
}) {
	const { handleTextChange, onTextBlur, editableTextId } = options;
	const { id, details } = item;

	const {
		transform: _t,
		top: _top,
		left: _left,
		pointerEvents: _pe,
		...restStyles
	} = calculateContainerStyles(details, {}, {}, item.type);

	const playheadMs = options.playheadMs ?? ((options.frame ?? 0) / (options.fps || 30)) * 1000;
	const text = (details.text as string) ?? "";

	const inName = (details as any).animations?.in?.name as string | undefined;
	const outName = (details as any).animations?.out?.name as string | undefined;
	const isHandwriting =
		inName === "handwritingIn" || outName === "handwritingOut";
	const useHandwriting = isHandwriting && text.length > 0;

	const animatedWordIndices = useMemo(() => {
		const raw = details.animatedWordIndices;
		if (!Array.isArray(raw)) return [];
		return raw as number[];
	}, [details.animatedWordIndices]);

	const words = useMemo(
		() => (text.length > 0 ? text.split(/\s+/).filter(Boolean) : []),
		[text],
	);

	const usePerWord = animatedWordIndices.length > 0 && words.length > 0 && !useHandwriting;

	const perWordEntryStyles = useMemo(() => {
		if (!usePerWord) return {};
		const animName = inName ?? outName;
		const resolved = animName ? resolveGalleryAnimation(animName) : null;
		if (!resolved) return {};

		const clipStart = item.display.from;
		const clipEnd = item.display.to;
		const clipDuration = Math.max(0, clipEnd - clipStart);
		const rel = Math.max(0, playheadMs - clipStart);

		const effectiveDuration = Math.max(120, (details.animDurationMs as number) ?? 280);
		const stagger = Math.max(0, (details.perWordStaggerMs as number) ?? 40);
		const impactLevel = ((details.impactIntensity as number) ?? 0.5);
		const motionVariable = ((details.motionVariability as number) ?? 0.5);

		const isOut = !!outName && !inName;
		const outRemainingMs = clipDuration - rel;
		const outDur = Math.max(effectiveDuration, outRemainingMs);

		const styles: Record<number, React.CSSProperties> = {};
		for (const idx of animatedWordIndices) {
			if (idx >= words.length) continue;
			const delay = idx * stagger;
			const delayedRel = Math.max(0, rel - delay);
			const progress = isOut
				? Math.max(0, 1 - Math.max(0, outRemainingMs - delay) / outDur)
				: Math.min(1, delayedRel / effectiveDuration);
			styles[idx] = computeFrameBasedStyle(resolved, progress, isOut, impactLevel, motionVariable);
		}
		return styles;
	}, [usePerWord, animatedWordIndices, words.length, playheadMs, item.display.from, item.display.to, inName, outName, details.animDurationMs, details.perWordStaggerMs, details.impactIntensity, details.motionVariability]);

	const wrapperAnimationStyle = useMemo(() => {
		if (usePerWord) return {};
		return getAnimationOverlayStyle(item, playheadMs);
	}, [usePerWord, item, playheadMs]);

	const textStyles = calculateTextStyles(details);

	const children = (
		<div style={{ ...restStyles, ...(useHandwriting ? {} : wrapperAnimationStyle) }}>
			<div
				style={{
					height: "100%",
					display: "flex",
					justifyContent: "center",
					alignItems: "center",
				}}
			>
				{useHandwriting ? (
					<HandwritingText
						text={text}
						durationMs={600}
						style={textStyles}
					/>
				) : usePerWord ? (
					<div
						style={{
							...textStyles,
							display: "flex",
							flexWrap: "wrap",
							gap: 0,
							justifyContent: "center",
							alignItems: "center",
						}}
					>
						{words.map((w, i) => (
							<span
								key={i}
								style={{
									display: "inline-block",
									padding: "0 2px",
									willChange: "transform, opacity",
									...perWordEntryStyles[i],
								}}
							>
								{w}
							</span>
						))}
					</div>
				) : (
					<MotionText
						key={id}
						id={id}
						content={text}
						editable={editableTextId === id}
						onChange={handleTextChange}
						onBlur={onTextBlur}
						style={textStyles}
						details={details}
					/>
				)}
			</div>
		</div>
	);
	return BaseSequence({ item, options, children });
}
