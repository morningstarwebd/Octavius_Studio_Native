/**
 * timeline-tracks-layer.tsx
 *
 * Renders the track background lanes, group separators, virtual new-track preview lane,
 * and the collection of clips on the timeline canvas.
 */

import { getDragData } from "@/components/shared/drag-data";
import React from "react";
import { type Clip, getTrackGroup } from "../engine/engine-core";
import { LABEL_COLORS } from "./clip-context-menu";
import TimelineClip from "./items/timeline-clip";
import { PREVIEW_TRACK_ID } from "./new-track-drop-resolver";
import {
	TRACK_GROUP_HOVER_COLOR,
	getFileTypeFromDrag,
	getTrackGroups,
	isTrackValidForFileType,
} from "./timeline-drop-helpers";
import { NewTrackPreviewLane } from "./track-preview-lane";

export const getTypeColor = (type: string) => {
	switch (type) {
		case "video":
			return "bg-blue-600/30 border-blue-500/50 text-blue-200";
		case "audio":
			return "bg-green-600/30 border-green-500/50 text-green-200";
		case "image":
			return "bg-purple-600/30 border-purple-500/50 text-purple-200";
		case "text":
			return "bg-amber-600/30 border-amber-500/50 text-amber-200";
		default:
			return "bg-gray-600/30 border-gray-500/50 text-gray-200";
	}
};

interface TimelineTracksLayerProps {
	displayTracks: any[];
	tracks: any[];
	segmentHeights: Record<string, number>;
	getTrackHeight: (group: string) => number;
	hoveredTrackId: string | null;
	dropError: string | null;
	previewState: any;
	clips: Clip[];
	trackInfoById: Map<
		string,
		{ group: string; height: number; locked: boolean }
	>;
	trackPositions: Map<string, number>;
	pixelsPerMs: number;
	selectedIdSet: Set<string>;
	isDraggingClip: boolean;
	dragClipId: string | null;
	snapBoundaryClipId: string | null;
	activeTool: string;
	handleClipClickFor: (e: React.MouseEvent, clipId: string) => void;
	handleClipMouseDownFor: (e: React.MouseEvent, clipId: string) => void;
	handleClipMouseMoveFor: (e: React.MouseEvent, clipId: string) => void;
	handleClipMouseLeaveStable: () => void;
	handleTrimStartFor: (
		clipId: string,
		edge: "left" | "right",
		e: React.MouseEvent,
	) => void;
}

export const TimelineTracksLayer: React.FC<TimelineTracksLayerProps> = ({
	displayTracks,
	tracks,
	segmentHeights,
	getTrackHeight,
	hoveredTrackId,
	dropError,
	previewState,
	clips,
	trackInfoById,
	trackPositions,
	pixelsPerMs,
	selectedIdSet,
	isDraggingClip,
	dragClipId,
	snapBoundaryClipId,
	activeTool,
	handleClipClickFor,
	handleClipMouseDownFor,
	handleClipMouseMoveFor,
	handleClipMouseLeaveStable,
	handleTrimStartFor,
}) => {
	// Memoized derivations — not recomputed on every store notification.
	const trackGroups = React.useMemo(
		() => getTrackGroups(displayTracks),
		[displayTracks],
	);
	const typeColorByClipId = React.useMemo(
		() => new Map(clips.map((c) => [c.id, getTypeColor(c.type)])),
		[clips],
	);
	let cumulativeHeight = 0;

	return (
		<>
			{/* Track lanes with group separators */}
			{trackGroups.map(({ group, tracks: groupTracks }, groupIndex) => {
				const trackHeight = getTrackHeight(group);
				return (
					<div key={group}>
						{groupIndex > 0 && (
							<div
								className="border-b-2 border-primary/40"
								style={{ height: 4 }}
							/>
						)}
						{groupTracks.map((track) => {
							const trackTop = cumulativeHeight;
							cumulativeHeight += trackHeight;

							const isPreview = track.id === PREVIEW_TRACK_ID;
							if (isPreview) {
								return (
									<NewTrackPreviewLane
										key={`lane-${track.id}`}
										label={track.name ?? previewState.identity?.name ?? "V?"}
										payload={
											previewState.payload
												? {
														name: previewState.payload.name,
														type: previewState.payload.type,
														durationMs: previewState.payload.durationMs,
														x: previewState.payload.x,
														widthPx: previewState.payload.widthPx,
													}
												: null
										}
										trackHeight={trackHeight}
										collapsing={previewState.collapsing}
									/>
								);
							}

							const isThisTrackHovered = hoveredTrackId === track.id;
							const trackGroup = getTrackGroup(track);
							const fileType = getFileTypeFromDrag(getDragData());
							const isValidDrop =
								isTrackValidForFileType(trackGroup, fileType) && !dropError;

							let trackHoverStyle: React.CSSProperties = {};
							let trackHoverClass = "";
							if (isThisTrackHovered) {
								if (dropError || !isValidDrop) {
									trackHoverClass = "bg-red-500/15";
								} else {
									const hoverColor = TRACK_GROUP_HOVER_COLOR[trackGroup];
									if (hoverColor)
										trackHoverStyle = { backgroundColor: hoverColor };
									else trackHoverClass = "bg-primary/20";
								}
							}

							return (
								<div
									key={`lane-${track.id}`}
									className={`border-b border-border/35 transition-colors ${trackHoverClass}`}
									style={{
										height: trackHeight,
										overflow: "hidden",
										...trackHoverStyle,
									}}
									data-track-id={track.id}
									data-track-top={trackTop}
									data-track-group={trackGroup}
								/>
							);
						})}
					</div>
				);
			})}

			{/* Show message if no tracks */}
			{tracks.length === 0 && (
				<div className="absolute inset-0 flex items-center justify-center text-muted-foreground text-sm">
					No tracks yet. Add media to create tracks.
				</div>
			)}

			{/* Render clips */}
			{clips.map((clip) => {
				const trackInfo = trackInfoById.get(clip.trackId);
				const clipHeight = trackInfo?.height ?? getTrackHeight("video");
				const displayY = trackPositions.get(clip.trackId) ?? 0;
				const left = Math.round(clip.display.from * pixelsPerMs * 100) / 100;
				const width =
					Math.round(
						(clip.display.to - clip.display.from) * pixelsPerMs * 100,
					) / 100;

				const isClipEnabled = clip.details?.enabled !== false;
				const clipLabelColor = clip.label
					? LABEL_COLORS[clip.label]
					: undefined;
				const isAudio = clip.type === "audio";
				const waveformWidth = isAudio
					? Math.round(Math.max(width, 2) / 4) * 4
					: 0;
				const hasRecordly = !isAudio && clip.details?.recordly != null;

				return (
					<TimelineClip
						key={`clip-${clip.id}`}
						clipId={clip.id}
						left={left}
						width={width}
						top={displayY}
						height={clipHeight - 1}
						pixelsPerMs={pixelsPerMs}
						hasRecordly={hasRecordly}
						typeColorClass={typeColorByClipId.get(clip.id) ?? "bg-gray-600/30 border-gray-500/50 text-gray-200"}
						labelColor={clipLabelColor}
						isAudio={isAudio}
						isSelected={selectedIdSet.has(clip.id)}
						isDragging={isDraggingClip && dragClipId === clip.id}
						isSnapBoundary={snapBoundaryClipId === clip.id}
						showTrimHandles={
							width >= 8 &&
							(activeTool === "select" || activeTool === "rippleEdit")
						}
						cursorClass={
							isDraggingClip && dragClipId === clip.id
								? "cursor-grabbing"
								: activeTool === "select" || activeTool === "rippleEdit"
									? "cursor-grab"
									: "cursor-pointer"
						}
						label={clip.name || clip.type}
						enabled={isClipEnabled}
						waveformWidth={waveformWidth}
						onClick={handleClipClickFor}
						onMouseDown={handleClipMouseDownFor}
						onMouseMove={handleClipMouseMoveFor}
						onMouseLeave={handleClipMouseLeaveStable}
						onTrimStart={handleTrimStartFor}
					/>
				);
			})}
		</>
	);
};
