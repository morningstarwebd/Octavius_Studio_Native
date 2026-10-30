/**
 * Screen-recording auto-caption overlay.
 *
 * The caption *layout* (line breaking, paging, active word, animation) is
 * computed entirely by the recordly module's `buildActiveCaptionLayout`; this
 * file supplies only the injected text measurement (canvas metrics) and paints
 * the resolved lines. It is a thin renderer over the module's result, not a
 * second layout engine.
 */

import { memo, useMemo } from "react";
import {
	buildActiveCaptionLayout,
	type ActiveCaptionLayout,
	type AutoCaptionSettings,
	type CaptionCue,
} from "../../recordly";

/** Lazily-created measurement context; `null` when no canvas is available. */
let measureCanvas: HTMLCanvasElement | null | undefined;
let measureCtx: CanvasRenderingContext2D | null | undefined;

function getMeasureContext(font: string): CanvasRenderingContext2D | null {
	if (measureCanvas === undefined) {
		measureCanvas = typeof document !== "undefined" ? document.createElement("canvas") : null;
		measureCtx = measureCanvas ? measureCanvas.getContext("2d") ?? null : null;
	}
	if (measureCtx) measureCtx.font = font;
	return measureCtx ?? null;
}

function makeMeasureText(settings: AutoCaptionSettings): (text: string) => number {
	const font = `${settings.fontFamily} ${settings.fontSize}px`;
	const ctx = getMeasureContext(font);
	if (!ctx) {
		// Headless fallback: a stable approximation so line breaking still runs.
		return (text: string) => Math.max(1, text.length) * settings.fontSize * 0.5;
	}
	return (text: string) => ctx.measureText(text).width;
}

interface CaptionOverlayProps {
	cues: CaptionCue[];
	settings: AutoCaptionSettings;
	stageWidth: number;
	stageHeight: number;
	clipLocalMs: number;
}

function renderLayout(layout: ActiveCaptionLayout, settings: AutoCaptionSettings) {
	const highlightActive = settings.animationStyle !== "none" || layout.hasWordTimings;
	return (
		<div
			style={{
				display: "flex",
				flexDirection: "column",
				alignItems: "center",
				gap: settings.fontSize * 0.18,
			}}
		>
			{layout.visibleLines.map((line, lineIndex) => (
				<span key={lineIndex} style={{ whiteSpace: "pre-wrap" }}>
					{line.words.map((word, wordIndex) => {
						const active = highlightActive && word.state === "active";
						const spoken = word.state === "spoken";
						const color = active || spoken ? settings.textColor : settings.inactiveTextColor;
						return (
							<span
								key={wordIndex}
								style={{
									color,
									fontWeight: active ? 700 : settings.animationStyle === "none" ? 400 : 600,
								}}
							>
								{word.leadingSpace ? " " : ""}
								{word.text}
							</span>
						);
					})}
				</span>
			))}
		</div>
	);
}

export const ScreenRecordingCaptionOverlay = memo(function ScreenRecordingCaptionOverlay({
	cues,
	settings,
	stageWidth,
	stageHeight,
	clipLocalMs,
}: CaptionOverlayProps) {
	const maxWidthPx = Math.max(1, (settings.maxWidth / 100) * stageWidth);

	const layout = useMemo(() => {
		if (!settings.enabled || cues.length === 0) return null;
		return buildActiveCaptionLayout({
			cues,
			timeMs: clipLocalMs,
			settings,
			maxWidthPx,
			measureText: makeMeasureText(settings),
		});
		// settings/cues are stable object refs from the parsed recordly data;
		// clipLocalMs changes every frame, which is the intended hot input.
	}, [cues, settings, maxWidthPx, clipLocalMs]);

	if (!layout || layout.visibleLines.length === 0) return null;

	const bottomPx = (settings.bottomOffset / 100) * stageHeight;
	const boxRadiusPx = (settings.boxRadius / 100) * settings.fontSize;
	const backgroundColor =
		settings.backgroundOpacity > 0
			? `rgba(0,0,0,${(settings.backgroundOpacity * 0.7).toFixed(3)})`
			: "transparent";

	return (
		<div
			style={{
				position: "absolute",
				left: 0,
				right: 0,
				bottom: bottomPx,
				display: "flex",
				justifyContent: "center",
				pointerEvents: "none",
			}}
		>
			<div
				style={{
					maxWidth: maxWidthPx,
					fontFamily: settings.fontFamily,
					fontSize: settings.fontSize,
					lineHeight: 1.25,
					textAlign: "center",
					color: settings.textColor,
					background: backgroundColor,
					borderRadius: boxRadiusPx,
					padding: backgroundColor === "transparent" ? 0 : settings.fontSize * 0.35,
					opacity: layout.opacity,
					transform: `translateY(${layout.translateY}px) scale(${layout.scale})`,
				}}
			>
				{renderLayout(layout, settings)}
			</div>
		</div>
	);
});
