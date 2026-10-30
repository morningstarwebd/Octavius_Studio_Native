import type { ISize, ITrackItem } from "@/features/editor/types";
import { AbsoluteFill, Sequence } from "remotion";
import { useMemo } from "react";
import { calculateFrames } from "../utils/frames";
import { calculateContainerStyles } from "./styles";
import { useTransformOverrides, useTransformOverridesVersion } from "./transform-override-context";
import { ScreenRecordingLayer } from "./items/screen-recording-layer";

export interface SequenceItemOptions {
	handleTextChange?: (id: string, text: string) => void;
	fps: number;
	editableTextId?: string | null;
	currentTime?: number;
	zIndex?: number;
	onTextBlur?: (id: string, text: string) => void;
	size?: ISize;
	frame?: number;
	/** Raw playhead in milliseconds — use this for animations instead of frame. */
	playheadMs?: number;
	mutedTrackIds?: Set<string>;
	owningTrackId?: string;
	/** Live-path boundary hold (Bug B): extend this clip's rendered Sequence
	 *  end by N frames so its last frame stays visible past its logical end,
	 *  covering the next clip's <video> seek/load gap at a plain cut. */
	boundaryHoldFrames?: number;
}

export const BaseSequence = ({
	item,
	options,
	children
}: {
	item: ITrackItem;
	options: SequenceItemOptions;
	children: React.ReactNode;
}) => {
	const { details } = item as ITrackItem;
	const { fps, size: canvasSize } = options;
	const overridesRef = useTransformOverrides();
	// Re-render subscription: driver bumps this while paused (scrub/edits)
	// so override-driven styles repaint immediately.
	useTransformOverridesVersion();
	const { from, durationInFrames: baseDuration } = calculateFrames(
		{
			from: item.display.from,
			to: item.display.to
		},
		fps
	);
	// Bug B: extend the rendered window past the clip's logical end so the
	// outgoing clip's last frame covers the incoming clip's seek gap.
	const durationInFrames = baseDuration + (options.boundaryHoldFrames ?? 0);

	const crop = details.crop || {
		x: 0,
		y: 0,
		width: item.details.width,
		height: item.details.height
	};

	// IMPORTANT: pass `backgroundColor` (longhand) to overrides, not the
	// `background` shorthand. The container style function may also emit a
	// `backgroundColor` key, and React warns when one render has the
	// shorthand `background` and a subsequent render has the longhand
	// `backgroundColor` (or vice versa). Longhand-only keeps the style
	// object internally consistent.
	const background = details?.background as
		| { type?: string; value?: string }
		| string
		| undefined;
	const backgroundColor =
		typeof background === "object" && background?.type === "color"
			? background.value
			: typeof background === "string"
				? background
				: "transparent";

	const transform = overridesRef
		? { ...(item as any).transform, ...overridesRef.current.get(item.id) }
		: (item as any).transform;

	const containerStyle = useMemo(
		() => calculateContainerStyles(
			details,
			crop,
			{
				backgroundColor,
				pointerEvents: item.type === "audio" ? "none" : "auto",
				overflow:
					item.type !== "caption" && item.type !== "text"
						? "hidden"
						: "visible"
			},
			item.type,
			canvasSize,
			transform,
		),
		[details, crop, backgroundColor, item.type, canvasSize, transform],
	);

	return (
		<Sequence
			key={item.id}
			from={from}
			durationInFrames={durationInFrames || 1 / fps}
			style={{
				pointerEvents: "none"
			}}
		>
			<AbsoluteFill
				id={item.id}
				data-track-item="transition-element"
				className={`designcombo-scene-item id-${item.id} designcombo-scene-item-type-${item.type}`}
			style={containerStyle}
			>
				<ScreenRecordingLayer
					item={item}
					fps={fps}
					stageWidth={canvasSize?.width ?? (Number(details.width) || 1920)}
					stageHeight={canvasSize?.height ?? (Number(details.height) || 1080)}
				>
					{children}
				</ScreenRecordingLayer>
			</AbsoluteFill>
		</Sequence>
	);
};