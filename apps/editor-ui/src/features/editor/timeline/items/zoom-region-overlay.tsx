"use client";

/**
 * timeline/items/zoom-region-overlay.tsx
 *
 * Zoom regions of a screen-recording clip, drawn on the clip itself so region
 * geometry always comes from the timeline's own pixel scale. The overlay owns
 * no state, no clock and no selection: it reads the engine store and writes
 * through ordinary editor commands, so undo, persistence and the native mirror
 * behave exactly like a panel edit.
 */

import React, { useCallback, useRef } from "react";
import { type Clip, engineStore, nanoid } from "../../engine/engine-core";
import {
	useEngineDispatch,
	useEngineSelector,
} from "../../engine/engine-provider";
import {
	addZoomRegionCommand,
	deleteZoomRegionCommand,
	updateZoomRegionCommand,
} from "../../recordly/commands";
import { clamp } from "../../recordly/easing";
import { normalizeZoomRegions } from "../../recordly/normalize";
import { readRecordlyData } from "../../recordly/schema";
import type { RecordlyClipData, ZoomRegion } from "../../recordly/types";
import { retimeRegion } from "../../recordly/zoom-regions";

/** Span handed to a double-click "add here". */
const NEW_REGION_MS = 1200;

type DragEdge = "move" | "start" | "end";

interface DragState {
	edge: DragEdge;
	regionId: string;
	startClientX: number;
	origin: ZoomRegion;
}

interface ZoomRegionOverlayProps {
	clipId: string;
	pixelsPerMs: number;
}

/** Local px → clip-local ms, then the domain's own clamp contract. */
function edgeFor(kind: "body" | "left" | "right"): DragEdge {
	if (kind === "body") return "move";
	return kind === "left" ? "start" : "end";
}

export const ZoomRegionOverlay: React.FC<ZoomRegionOverlayProps> = ({
	clipId,
	pixelsPerMs,
}) => {
	const dispatch = useEngineDispatch();
	const clip = useEngineSelector(
		(state): Clip | undefined => state.clips[clipId],
	);
	const isSelected = useEngineSelector((state) =>
		state.ui.selection.includes(clipId),
	);
	const data = clip ? readRecordlyData(clip.details) : null;
	const durationMs = clip
		? Math.max(0, clip.display.to - clip.display.from)
		: 0;

	// A live snapshot for the drag: every pointermove must build its command
	// from the current namespace, not from the one that mounted the handler.
	const liveRef = useRef<{ data: RecordlyClipData | null; durationMs: number }>(
		{
			data,
			durationMs,
		},
	);
	liveRef.current = { data, durationMs };
	const dragRef = useRef<DragState | null>(null);

	const commit = useCallback(
		(drag: DragState, clientX: number) => {
			const { data: current, durationMs: limit } = liveRef.current;
			if (!current) return;
			const deltaMs = (clientX - drag.startClientX) / pixelsPerMs;
			const targetMs =
				drag.edge === "end" ? drag.origin.endMs + deltaMs : drag.origin.startMs + deltaMs;
			const next = retimeRegion(drag.origin, drag.edge, targetMs, limit);
			if (
				next.startMs === drag.origin.startMs &&
				next.endMs === drag.origin.endMs
			) {
				return;
			}
			dispatch(
				updateZoomRegionCommand(clipId, current, drag.regionId, {
					startMs: next.startMs,
					endMs: next.endMs,
				}),
			);
		},
		[clipId, dispatch, pixelsPerMs],
	);

	const startDrag = (
		event: React.PointerEvent<HTMLDivElement>,
		kind: "body" | "left" | "right",
		region: ZoomRegion,
	) => {
		if (event.button !== 0) return;
		event.stopPropagation();
		event.currentTarget.setPointerCapture(event.pointerId);
		engineStore.beginBatch();
		dragRef.current = {
			edge: edgeFor(kind),
			regionId: region.id,
			startClientX: event.clientX,
			origin: region,
		};
	};

	const onPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
		const drag = dragRef.current;
		if (!drag) return;
		commit(drag, event.clientX);
	};

	const endDrag = () => {
		const drag = dragRef.current;
		if (!drag) return;
		dragRef.current = null;
		// Pointer capture on the handle releases itself on pointerup; all that is
		// left is folding the drag into one undo entry.
		engineStore.endBatch(`screen recording.${drag.edge}.${drag.regionId}`);
	};

	const addAtClientX = (event: React.MouseEvent<HTMLDivElement>) => {
		const { data: current, durationMs: limit } = liveRef.current;
		if (!current || limit <= 0) return;
		const rect = event.currentTarget.getBoundingClientRect();
		const atMs = Math.round((event.clientX - rect.left) / pixelsPerMs);
		const startMs = clamp(
			atMs - NEW_REGION_MS / 2,
			0,
			Math.max(0, limit - NEW_REGION_MS),
		);
		const region: ZoomRegion = {
			id: `zoom-${nanoid()}`,
			startMs,
			endMs: Math.min(limit, startMs + NEW_REGION_MS),
			depth: 3,
			focus: { cx: 0.5, cy: 0.5 },
			mode: "auto",
		};
		dispatch(addZoomRegionCommand(clipId, current, region));
	};

	const removeRegion = (event: React.MouseEvent, region: ZoomRegion) => {
		if (!event.altKey) return;
		event.stopPropagation();
		const { data: current } = liveRef.current;
		if (!current) return;
		dispatch(deleteZoomRegionCommand(clipId, current, region.id));
	};

	if (!data || data.camera.regions.length === 0) return null;

	const regions = normalizeZoomRegions(data.camera.regions, durationMs);
	const height = isSelected ? 18 : 12;

	return (
		<div
			className="absolute inset-x-0 bottom-0 z-[6] flex items-end"
			style={{ height }}
			onDoubleClick={addAtClientX}
			onPointerMove={onPointerMove}
			onPointerUp={endDrag}
			onPointerCancel={endDrag}
		>
			{regions.map((region) => {
				const left = region.startMs * pixelsPerMs;
				const width = Math.max(
					3,
					(region.endMs - region.startMs) * pixelsPerMs,
				);
				return (
					<div
						key={region.id}
						className="absolute bottom-0 flex h-full items-center overflow-hidden rounded-[2px] border border-[#7FD1FF73] bg-[#37A6F033]"
						style={{ left, width }}
						title={`Zoom ${region.depth} · ${(region.startMs / 1000).toFixed(2)}s – ${(region.endMs / 1000).toFixed(2)}s · Alt-click to delete`}
						onMouseDown={(event) => event.stopPropagation()}
						onPointerDown={(event) => startDrag(event, "body", region)}
						onDoubleClick={(event) => event.stopPropagation()}
						onClick={(event) => removeRegion(event, region)}
					>
						{isSelected && width > 24 ? (
							<span className="px-1 text-[8px] leading-none font-mono text-[#BFE6FF]">
								{region.depth}
							</span>
						) : null}
						{isSelected ? (
							<>
								<div
									className="absolute inset-y-0 left-0 w-1 cursor-ew-resize bg-[#7FD1FF4D] hover:bg-amber-400/70"
									onPointerDown={(event) => startDrag(event, "left", region)}
								/>
								<div
									className="absolute inset-y-0 right-0 w-1 cursor-ew-resize bg-[#7FD1FF4D] hover:bg-amber-400/70"
									onPointerDown={(event) => startDrag(event, "right", region)}
								/>
							</>
						) : null}
					</div>
				);
			})}
		</div>
	);
};

export default ZoomRegionOverlay;
