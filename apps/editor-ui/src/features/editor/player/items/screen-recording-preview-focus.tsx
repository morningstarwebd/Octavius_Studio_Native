"use client";

/**
 * Preview focus drag for a screen-recording zoom.
 *
 * While a recording clip is selected and the playhead sits inside one of its
 * zoom regions, the visible footage rect becomes a focus surface: dragging
 * moves the zoom centre to the pointer through `updateZoomRegionCommand`, the
 * same command the panel and timeline use. The gesture is undo-batched, the
 * component owns no clock and no selection, and it renders nothing whenever no
 * dominant region exists — so ordinary monitor clicks keep their meaning.
 *
 * The focus surface is the footage rect (`maskX/maskY/maskWidth/maskHeight`),
 * not the whole stage: padding and letterboxing stay click-through, and the
 * 0..1 pointer fraction is exactly the domain's focus space.
 */

import React, { useCallback, useRef } from "react";
import { engineStore } from "../../engine/engine-core";
import {
	useEngineDispatch,
	useEngineSelector,
} from "../../engine/engine-provider";
import { selectCanvasSize, selectPlayheadTime } from "../../engine/selectors";
import { findDominantRegion } from "../../recordly/zoom-regions";
import { readRecordlyData } from "../../recordly/schema";
import { resolveCameraGeometry } from "../../recordly/layout";
import { updateZoomRegionCommand } from "../../recordly/commands";
import { focusFromPreviewPoint } from "../../recordly/preview-focus";
import type { ZoomDepth, ZoomFocus } from "../../recordly/types";
import { resolveRecordingVideoSize } from "../../recordly/video-size";

interface FocusGesture {
	clipId: string;
	regionId: string;
	depth: ZoomDepth;
	pointerId: number;
}

export const ScreenRecordingPreviewFocus: React.FC = () => {
	const dispatch = useEngineDispatch();
	const clipId = useEngineSelector((state) =>
		state.ui?.selection?.length === 1 ? state.ui.selection[0] : null,
	);
	const clip = useEngineSelector((state) =>
		clipId ? state.clips[clipId] : undefined,
	);
	const playheadMs = useEngineSelector(selectPlayheadTime);
	const canvasSize = useEngineSelector(selectCanvasSize);

	const data = clip ? readRecordlyData(clip.details) : null;
	const from = clip?.display.from ?? 0;
	const to = clip?.display.to ?? 0;
	const durationMs = Math.max(0, to - from);
	const inClip = clip != null && playheadMs >= from && playheadMs <= to;
	const clipLocalMs = Math.min(durationMs, Math.max(0, playheadMs - from));
	const dominant =
		data?.enabled && inClip
			? findDominantRegion(data.camera.regions, clipLocalMs, data.camera)
			: null;
	const region = dominant?.region ?? null;

	const gestureRef = useRef<FocusGesture | null>(null);
	const pendingFocusRef = useRef<ZoomFocus | null>(null);
	const rafRef = useRef<number | null>(null);

	// One rAF-coalesced write per frame: the store cascade rebuilds the clip and
	// the preview, which is the same budget the hand-tool drag protects.
	const commit = useCallback(() => {
		rafRef.current = null;
		const focus = pendingFocusRef.current;
		pendingFocusRef.current = null;
		const gesture = gestureRef.current;
		if (!focus || !gesture) return;
		// Read the fresh clip: earlier frames of this gesture (and any other
		// authoring) must not be rolled back by a stale render snapshot.
		const stored = engineStore.getState().clips[gesture.clipId];
		const current = stored ? readRecordlyData(stored.details) : null;
		if (!current) return;
		const target = current.camera.regions.find(
			(candidate) => candidate.id === gesture.regionId,
		);
		if (!target) return;
		// An authored focus the user dragged by hand is manual by definition;
		// otherwise cursor-follow would silently override it every frame.
		const followControlsFocus =
			current.camera.cursorFollow && !current.camera.classicMode;
		dispatch(
			updateZoomRegionCommand(gesture.clipId, current, gesture.regionId, {
				focus,
				...(followControlsFocus ? { mode: "manual" as const } : {}),
			}),
		);
	}, [dispatch]);

	const focusAt = (
		event: React.PointerEvent<HTMLDivElement>,
		depth: ZoomDepth,
	): ZoomFocus | null => {
		const rect = event.currentTarget.getBoundingClientRect();
		if (rect.width <= 0 || rect.height <= 0) return null;
		return focusFromPreviewPoint(
			{
				x: (event.clientX - rect.left) / rect.width,
				y: (event.clientY - rect.top) / rect.height,
			},
			depth,
		);
	};

	const onPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
		if (event.button !== 0 || !region || !clip) return;
		event.preventDefault();
		event.stopPropagation();
		event.currentTarget.setPointerCapture(event.pointerId);
		gestureRef.current = {
			clipId: clip.id,
			regionId: region.id,
			depth: region.depth,
			pointerId: event.pointerId,
		};
		engineStore.beginBatch();
		pendingFocusRef.current = focusAt(event, region.depth);
		commit();
	};

	const onPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
		const gesture = gestureRef.current;
		if (!gesture || gesture.pointerId !== event.pointerId) return;
		const focus = focusAt(event, gesture.depth);
		if (!focus) return;
		pendingFocusRef.current = focus;
		if (rafRef.current === null) {
			rafRef.current = requestAnimationFrame(commit);
		}
	};

	const endGesture = (event: React.PointerEvent<HTMLDivElement>) => {
		const gesture = gestureRef.current;
		if (!gesture || gesture.pointerId !== event.pointerId) return;
		if (rafRef.current !== null) {
			cancelAnimationFrame(rafRef.current);
			rafRef.current = null;
		}
		commit();
		gestureRef.current = null;
		engineStore.endBatch(`screen recording.zoom.focus.${gesture.regionId}`);
		try {
			event.currentTarget.releasePointerCapture(event.pointerId);
		} catch {
			// Capture is already gone (pointercancel); nothing to release.
		}
	};

	if (!region || !clip || !data?.enabled) return null;

	const video = resolveRecordingVideoSize(data, clip.details);
	const geometry = resolveCameraGeometry(
		data.appearance,
		canvasSize.width,
		canvasSize.height,
		video.width,
		video.height,
	);
	if (!(geometry.maskWidth > 0 && geometry.maskHeight > 0)) return null;

	return (
		<div
			data-screen-recording-focus="true"
			title="Drag to move the zoom focus"
			style={{
				position: "absolute",
				left: geometry.maskX,
				top: geometry.maskY,
				width: geometry.maskWidth,
				height: geometry.maskHeight,
				pointerEvents: "auto",
				cursor: "grab",
				touchAction: "none",
			}}
			onPointerDown={onPointerDown}
			onPointerMove={onPointerMove}
			onPointerUp={endGesture}
			onPointerCancel={endGesture}
			onClick={(event) => event.stopPropagation()}
			onDoubleClick={(event) => event.stopPropagation()}
		/>
	);
};

export default ScreenRecordingPreviewFocus;
