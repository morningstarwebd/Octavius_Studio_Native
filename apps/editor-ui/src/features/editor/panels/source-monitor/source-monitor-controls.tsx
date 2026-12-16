"use client";

/**
 * source-monitor-controls.tsx — Source Monitor control rows (extracted from
 * SourceMonitor.tsx to respect module line limits, same pattern as
 * source-monitor-chrome.tsx): the timecode/quality info row, the transport
 * row and the Insert/Overwrite editing strip. Purely presentational — every
 * handler is an existing store action owned by SourceMonitor. The violet
 * accent is reserved for the current timecode, active toggles, the play
 * button and selected states; everything else stays neutral.
 */

import React from "react";
import {
	CornerDownLeft,
	Flag,
	LayoutGrid,
	Pause,
	Play,
	Replace,
	Scan,
	StepBack,
	StepForward,
	Video,
	Volume2,
	X,
} from "lucide-react";
import { TransportButton } from "./source-monitor-chrome";

const pillClass =
	"flex h-7 shrink-0 items-center justify-center gap-1 rounded-md px-2 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-white/[0.06] hover:text-foreground disabled:pointer-events-none disabled:opacity-35";
const pillActiveClass =
	"text-[#B7A9E8] hover:text-[#B7A9E8]";

/** Timecode + preview-quality row: current TC (accent), Fit/resolution,
 *  safe-area and grid toggles, duration; sub-row keeps In/Out, selected
 *  duration and frame count visible. */
export function SourceInfoRow({
	currentTc,
	durationTc,
	inTc,
	outTc,
	selTc,
	frameText,
	hasSession,
	showSafe,
	showGrid,
	onToggleSafe,
	onToggleGrid,
}: {
	currentTc: string;
	durationTc: string;
	inTc: string;
	outTc: string;
	selTc: string;
	frameText: string;
	hasSession: boolean;
	showSafe: boolean;
	showGrid: boolean;
	onToggleSafe: () => void;
	onToggleGrid: () => void;
}) {
	return (
		<div className="shrink-0 px-2.5 pt-2">
			<div className="flex items-center gap-2">
				<span
					className="shrink-0 font-mono text-[13px] tabular-nums text-[#B7A9E8]"
					title="Source timecode"
				>
					{currentTc}
				</span>
				<span className="flex min-w-0 flex-1 items-center justify-center gap-1.5">
					<button
						type="button"
						aria-pressed="true"
						title="Fit — the preview always letterboxes to the monitor"
						className={`${pillClass} ${pillActiveClass}`}
					>
						Fit
					</button>
					<button
						type="button"
						disabled
						title="Playback resolution — Phase 5"
						className={pillClass}
					>
						1/2
					</button>
					<button
						type="button"
						aria-pressed={showSafe}
						title="Safe areas (action/title)"
						onClick={onToggleSafe}
						className={`${pillClass} ${showSafe ? pillActiveClass : ""}`}
					>
						<Scan className="h-3.5 w-3.5" />
					</button>
					<button
						type="button"
						aria-pressed={showGrid}
						title="Rule-of-thirds grid"
						onClick={onToggleGrid}
						className={`${pillClass} ${showGrid ? pillActiveClass : ""}`}
					>
						<LayoutGrid className="h-3.5 w-3.5" />
					</button>
				</span>
				<span
					className="shrink-0 font-mono text-[13px] tabular-nums text-foreground/80"
					title="Source duration"
				>
					{durationTc}
				</span>
			</div>
			{hasSession && (
			<div className="mt-1 flex items-baseline justify-between gap-2 font-mono text-[10px] tabular-nums text-muted-foreground">
				<span className="min-w-0 truncate" title="In point">
					In {inTc}
				</span>
				<span className="min-w-0 truncate" title="Selected duration">
					{selTc}
				</span>
				<span className="min-w-0 truncate" title="Out point">
					Out {outTc}
				</span>
				<span className="shrink-0" title="Frame">
					{frameText}
				</span>
			</div>
			)}
		</div>
	);
}

/** Transport row: go-to-in/out, J/L shuttle, frame stepping, prominent play. */
export function SourceTransportRow({
	playing,
	hasSession,
	onGoToIn,
	onGoToOut,
	onStepBack,
	onStepFwd,
	onPlayToggle,
}: {
	playing: boolean;
	hasSession: boolean;
	onGoToIn: () => void;
	onGoToOut: () => void;
	onStepBack: () => void;
	onStepFwd: () => void;
	onPlayToggle: () => void;
}) {
	return (
		<div className="flex shrink-0 items-center justify-center gap-1 px-2 py-2">
			<TransportButton title="Go to In (Shift+I)" disabled={!hasSession} onClick={onGoToIn}>
				<span className="text-[13px] leading-none">{"{"}</span>
			</TransportButton>
			<TransportButton title="Previous frame (←)" disabled={!hasSession} onClick={onStepBack}>
				<StepBack className="h-3.5 w-3.5" />
			</TransportButton>
			<TransportButton
				title={playing ? "Pause (K / Space)" : "Play (L / Space)"}
				primary
				disabled={!hasSession}
				onClick={onPlayToggle}
			>
				{playing ? <Pause className="h-4 w-4" /> : <Play className="h-4 w-4" />}
			</TransportButton>
			<TransportButton title="Next frame (→)" disabled={!hasSession} onClick={onStepFwd}>
				<StepForward className="h-3.5 w-3.5" />
			</TransportButton>
			<TransportButton title="Go to Out (Shift+O)" disabled={!hasSession} onClick={onGoToOut}>
				<span className="text-[13px] leading-none">{"}"}</span>
			</TransportButton>
		</div>
	);
}

/** Editing action strip: Insert/Overwrite, mark In/Out, marker, clear,
 *  and the video/audio stream drag handles. */
export function SourceActionStrip({
	canEdit,
	draggable,
	onInsert,
	onOverwrite,
	onSetIn,
	onSetOut,
	onAddMarker,
	onClearMarks,
	onDragStartVideo,
	onDragStartAudio,
}: {
	canEdit: boolean;
	draggable: boolean;
	onInsert: () => void;
	onOverwrite: () => void;
	onSetIn: () => void;
	onSetOut: () => void;
	onAddMarker: () => void;
	onClearMarks: () => void;
	onDragStartVideo: (e: React.DragEvent<HTMLButtonElement>) => void;
	onDragStartAudio: (e: React.DragEvent<HTMLButtonElement>) => void;
}) {
	return (
		<div className="no-scrollbar flex shrink-0 items-center gap-1.5 overflow-x-auto border-t border-border/60 px-2 py-2">
			<button
				type="button"
				disabled={!canEdit}
				onClick={onInsert}
				title="Insert source selection at playhead (,)"
				className={pillClass}
			>
				<CornerDownLeft className="h-3.5 w-3.5" />
				Insert
			</button>
			<button
				type="button"
				disabled={!canEdit}
				onClick={onOverwrite}
				title="Overwrite at playhead (.)"
				className={pillClass}
			>
				<Replace className="h-3.5 w-3.5" />
				Overwrite
			</button>
			<span className="h-4 w-px shrink-0 bg-border/60" aria-hidden />
			<TransportButton title="Mark In (I)" disabled={!canEdit} onClick={onSetIn}>
				<span className="text-[11px]">[</span>
			</TransportButton>
			<TransportButton title="Mark Out (O)" disabled={!canEdit} onClick={onSetOut}>
				<span className="text-[11px]">]</span>
			</TransportButton>
			<TransportButton
				title="Add source marker (M); Shift+M next, Shift+Alt+M previous"
				disabled={!canEdit}
				onClick={onAddMarker}
			>
				<Flag className="h-3.5 w-3.5" />
			</TransportButton>
			<TransportButton title="Clear In/Out" disabled={!canEdit} onClick={onClearMarks}>
				<X className="h-3.5 w-3.5" />
			</TransportButton>
			<span className="h-4 w-px shrink-0 bg-border/60" aria-hidden />
			<TransportButton
				title="Drag video only to timeline"
				disabled={!canEdit}
				draggable={draggable}
				onDragStart={onDragStartVideo}
			>
				<Video className="h-3.5 w-3.5" />
			</TransportButton>
			<TransportButton
				title="Drag audio only to timeline"
				disabled={!canEdit}
				draggable={draggable}
				onDragStart={onDragStartAudio}
			>
				<Volume2 className="h-3.5 w-3.5" />
			</TransportButton>
		</div>
	);
}

/** Preview overlays: corner brackets always; rule-of-thirds grid and
 *  action/title safe areas when toggled from the info row. */
export function SourceViewportOverlays({
	showGrid,
	showSafe,
}: {
	showGrid: boolean;
	showSafe: boolean;
}) {
	return (
		<div aria-hidden className="pointer-events-none absolute inset-0">
			<span className="absolute left-2 top-2 h-3.5 w-3.5 border-l border-t border-white/45" />
			<span className="absolute right-2 top-2 h-3.5 w-3.5 border-r border-t border-white/45" />
			<span className="absolute bottom-2 left-2 h-3.5 w-3.5 border-b border-l border-white/45" />
			<span className="absolute bottom-2 right-2 h-3.5 w-3.5 border-b border-r border-white/45" />
			{showGrid && (
				<div
					className="absolute inset-0"
					style={{
						backgroundImage:
							"linear-gradient(to right, rgba(255,255,255,0.16) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.16) 1px, transparent 1px)",
						backgroundSize: "33.333% 33.333%",
					}}
				/>
			)}
			{showSafe && (
				<>
					<div className="absolute inset-[5%] border border-white/25" />
					<div className="absolute inset-[10%] border border-dashed border-white/35" />
				</>
			)}
		</div>
	);
}
