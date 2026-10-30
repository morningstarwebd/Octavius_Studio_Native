"use client";

/**
 * timeline/items/timeline-clip.tsx
 *
 * Memoized single-clip renderer for the Timeline.
 *
 * Previously every clip was rendered inline in the Timeline root: any root
 * re-render (drag dispatch, zoom, selection change, tool switch) reconciled
 * every clip. This component takes ONLY primitives (plus stable callbacks),
 * so React.memo re-renders exactly the clips whose geometry/selection state
 * actually changed — e.g. during a drag, only the dragged clip (and its
 * snap-boundary neighbours) repaint instead of the whole track stack.
 *
 * Handlers are invoked with (event) and the parent callback receives the
 * clipId it bound when creating the prop — the child never closes over
 * changing objects.
 */

import React, { memo } from "react";
import AudioWaveform from "./audio-waveform";
import { ZoomRegionOverlay } from "./zoom-region-overlay";

export interface TimelineClipProps {
	clipId: string;
	/** Rounded px positions (2 decimals) — parent owns the rounding. */
	left: number;
	width: number;
	top: number;
	height: number;
	/**
	 * Only the parent knows the pixel scale, and only a screen-recording clip
	 * mounts the overlay: the parent resolves `hasRecordly` from the clip it
	 * already holds so ordinary clips pay no subscriptions.
	 */
	pixelsPerMs: number;
	hasRecordly: boolean;
	/** Tailwind border class from clip type when no label color is set. */
	typeColorClass: string;
	/** LABEL_COLORS entry when the clip has a label color, else undefined. */
	labelColor: string | undefined;
	isAudio: boolean;
	isSelected: boolean;
	isDragging: boolean;
	isSnapBoundary: boolean;
	/** Show left/right trim handles (select/ripple tools on a big-enough clip). */
	showTrimHandles: boolean;
	cursorClass: string;
	/** clip.name || clip.type — parent resolves. */
	label: string;
	enabled: boolean;
	/** Quantized waveform width so the SVG path doesn't rebuild per px of drag. */
	waveformWidth: number;
	/**
	 * Handlers are module-stable singletons on the parent; the child passes its
	 * own clipId so the parent never needs per-clip closures (which would
	 * invalidate memo on every render).
	 */
	onClick: (e: React.MouseEvent, clipId: string) => void;
	onMouseDown: (e: React.MouseEvent, clipId: string) => void;
	onMouseMove: (e: React.MouseEvent, clipId: string) => void;
	onMouseLeave: () => void;
	onTrimStart: (
		clipId: string,
		edge: "left" | "right",
		e: React.MouseEvent,
	) => void;
}

const TimelineClipComponent: React.FC<TimelineClipProps> = ({
	clipId,
	left,
	width,
	top,
	height,
	pixelsPerMs,
	hasRecordly,
	typeColorClass,
	labelColor,
	isAudio,
	isSelected,
	isDragging,
	isSnapBoundary,
	showTrimHandles,
	cursorClass,
	label,
	enabled,
	waveformWidth,
	onClick,
	onMouseDown,
	onMouseMove,
	onMouseLeave,
	onTrimStart,
}) => {
	const isVerySmall = width < 8;

	return (
		<div
			className={`clip absolute text-white select-none ${
				labelColor ? "" : isAudio ? "border-[#6FD3A4]" : typeColorClass
			} ${
				isSnapBoundary ? "ring-[1.5px] ring-blue-400/60" : ""
			} ${cursorClass}`}
			style={{
				left: `${left}px`,
				width: `${Math.max(width, 2)}px`,
				height,
				top: `${top}px`,
				opacity: enabled ? 1 : 0.35,
				borderRadius: isVerySmall ? 2 : 4,
				borderWidth: isVerySmall ? "0px" : isSelected ? "2px" : "1px",
				borderStyle: "solid",
				borderColor: isVerySmall
					? "transparent"
					: isSelected
						? "rgba(255,255,255,0.9)"
						: labelColor || undefined,
				backgroundColor: labelColor
					? `${labelColor}D0`
					: isAudio
						? "rgba(20, 20, 24, 0.85)"
						: undefined,
				overflow: "hidden",
				zIndex: isSelected ? 5 : undefined,
				boxShadow: isVerySmall
					? undefined
					: isSelected
						? "0 0 10px rgba(255,255,255,0.4), inset 0 1px 0 rgba(255,255,255,0.16)"
						: isAudio
							? "inset 0 1px 0 rgba(255,255,255,0.18)"
							: "inset 0 1px 0 rgba(255,255,255,0.16), inset 0 -12px 18px rgba(0,0,0,0.18)",
				transition: "opacity 0.15s ease, box-shadow 0.15s ease",
			}}
			onClick={(e) => onClick(e, clipId)}
			onContextMenu={(e) => {
				e.preventDefault();
				onClick(e, clipId);
			}}
			onMouseDown={(e) => onMouseDown(e, clipId)}
			onMouseMove={(e) => onMouseMove(e, clipId)}
			onMouseLeave={onMouseLeave}
		>
			{showTrimHandles && (
				<>
					<div
						className="absolute left-0 top-0 w-1.5 h-full cursor-ew-resize z-20 hover:bg-amber-400/70 rounded-l-sm"
						title="Drag to trim · Hold Shift to extend beyond source selection"
						onMouseDown={(e) => onTrimStart(clipId, "left", e)}
					/>
					<div
						className="absolute right-0 top-0 w-1.5 h-full cursor-ew-resize z-20 hover:bg-amber-400/70 rounded-r-sm"
						title="Drag to trim · Hold Shift to extend beyond source selection"
						onMouseDown={(e) => onTrimStart(clipId, "right", e)}
					/>
				</>
			)}
			{isAudio && waveformWidth > 0 && (
				<AudioWaveform clipId={clipId} width={waveformWidth} height={height} />
			)}
			{hasRecordly && !isAudio && (
				<ZoomRegionOverlay clipId={clipId} pixelsPerMs={pixelsPerMs} />
			)}
			{width >= 40 && (
				<div className="px-1.5 py-0.5 text-[9px] truncate font-medium leading-tight overflow-hidden relative z-10">
					{label}
				</div>
			)}
		</div>
	);
};

export const TimelineClip = memo(TimelineClipComponent);
export default TimelineClip;
