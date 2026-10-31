/**
 * timeline-drag-session.ts
 *
 * One clip-drag gesture, start to finish.
 *
 * WHY THIS EXISTS
 * ---------------
 * The old drag applied every rAF frame through the dispatch facade, which
 * mirrored each frame to Rust, and asked the snap engine for a *collision
 * clamped* position. On a track whose clips are back-to-back the only legal
 * slot for the dragged clip is its origin, so every frame was clamped to 0:
 * the clip looked frozen, and the Rust store never moved either. Releasing the
 * mouse committed that frozen position.
 *
 * THE CONTRACT NOW
 * ----------------
 *  - During the drag the local store is the only writer: positions follow the
 *    pointer (+ auto-scroll) with magnetic snapping but no collision wall.
 *  - On release the gesture becomes ONE transaction: a final placement for the
 *    whole link group, then overwrite resolution for whatever the drop covers
 *    (see `timeline-overwrite.ts`), mirrored to Rust in ONE native batch.
 *  - Escape restores the pre-drag snapshot and writes nothing anywhere.
 *  - Listeners live on `window`, so leaving the timeline mid-drag no longer
 *    commits the drag; blur finalises it so a native batch can never leak.
 */

"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import {
	engineStore,
	createTrack,
	getLinkedClipIds,
	type EditorCommand,
	type Project,
} from "../engine/engine-core";
import { addTrack, moveClip } from "../engine/commands";
import { snapEngine } from "../engine/subsystems/snap-engine";
import { nativeContentRouter } from "../bridge/native-content-driver";
import { nativePersistenceClient } from "../bridge/native-persistence-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { isNativeShell } from "../bridge/native-event-bridge";
import { resolveDragTargetLane, moveLinkedClips } from "./timeline-drag-manager";
import { planOverwriteCommands } from "./timeline-overwrite";
import { trackPreviewManager } from "./track-preview-manager";

const EDGE_SCROLL_ZONE_PX = 40;
const EDGE_SCROLL_STEP_PX = 18;
const POSITION_EPSILON_MS = 0.5;

interface DragSession {
	clipId: string;
	startX: number;
	startTime: number;
	startScrollLeft: number;
	snapshot: Project;
}

interface DragState {
	active: boolean;
	clipId: string | null;
}

export interface TimelineDragOptions {
	pixelsPerMs: number;
	snapEnabled: boolean;
	tracks: any[];
	segmentHeights: Record<string, number>;
	timelineRef: React.RefObject<HTMLDivElement | null>;
	previewState: { active: boolean; identity: { name: string; order: number } | null };
}

export interface TimelineDragApi {
	isDraggingClip: boolean;
	dragClipId: string | null;
	snapBoundaryClipId: string | null;
	beginClipDrag: (e: { clientX: number; clientY: number }, clipId: string) => void;
}

function pointerOverPreviewLane(pointer: { x: number; y: number } | null): boolean {
	if (!pointer) return false;
	const lane = document.querySelector("[data-preview-track]") as HTMLElement | null;
	if (!lane) return false;
	const rect = lane.getBoundingClientRect();
	return pointer.y >= rect.top && pointer.y <= rect.bottom;
}

/** Mirror the committed gesture to Rust as one undoable batch. */
function mirrorGestureToNative(commands: EditorCommand[]): void {
	if (commands.length === 0 || !isNativeShell()) return;
	void (async () => {
		try {
			await nativeContentRouter.batchBegin();
			for (const command of commands) await nativeContentRouter.dispatch(command);
			await nativeContentRouter.batchEnd();
		} catch (error) {
			console.error("[timeline] native drag commit failed", error);
			try { await nativeContentRouter.batchCancel(true); } catch { /* reported above */ }
			// The local projection is optimistic; restore it from Rust truth so
			// a failed commit cannot leave the two stores describing different
			// timelines.
			void (async () => {
				const project = await nativePersistenceClient.getProject();
				if (project) await hydrateFromNativeProject(project);
			})().catch(() => {});
		}
	})();
}

export function useTimelineDragSession(options: TimelineDragOptions): TimelineDragApi {
	const [state, setState] = useState<DragState>({ active: false, clipId: null });
	const [snapBoundaryClipId, setSnapBoundaryClipId] = useState<string | null>(null);

	const sessionRef = useRef<DragSession | null>(null);
	const pointerRef = useRef<{ x: number; y: number } | null>(null);
	const lastAppliedRef = useRef<{ start: number; lane: string | null } | null>(null);
	const didMoveRef = useRef(false);
	const flushRafRef = useRef<number | null>(null);
	const edgeRef = useRef<-1 | 0 | 1>(0);
	const autoScrollRafRef = useRef<number | null>(null);

	const { pixelsPerMs, snapEnabled, tracks, segmentHeights, timelineRef, previewState } = options;

	const flush = useCallback(() => {
		flushRafRef.current = null;
		const session = sessionRef.current;
		const pointer = pointerRef.current;
		if (!session || !pointer) return;
		const state = engineStore.getState();
		const clip = state.clips[session.clipId];
		if (!clip) return;

		const scrollDelta = (timelineRef.current?.scrollLeft ?? 0) - session.startScrollLeft;
		let newStart = Math.max(
			0,
			session.startTime + (pointer.x - session.startX + scrollDelta) / pixelsPerMs,
		);

		const { moveLane } = resolveDragTargetLane(
			pointer, clip, tracks, segmentHeights, timelineRef, previewState, pixelsPerMs, newStart,
		);

		if (snapEnabled) {
			const snap = snapEngine.magneticSnap(
				newStart,
				clip.display.to - clip.display.from,
				pixelsPerMs,
				session.clipId,
				moveLane ?? clip.trackId,
				{ allowOverlap: true },
			);
			newStart = snap.position;
			setSnapBoundaryClipId(snap.snapEdge !== null ? snap.boundaryClipId : null);
		}

		const appliedLane = moveLane ?? null;
		const last = lastAppliedRef.current;
		if (
			last &&
			last.lane === appliedLane &&
			Math.abs(last.start - newStart) < POSITION_EPSILON_MS
		) {
			return;
		}
		lastAppliedRef.current = { start: newStart, lane: appliedLane };
		didMoveRef.current = true;
		engineStore.dispatch(moveClip(session.clipId, newStart, moveLane));
		moveLinkedClips(state, clip, session.clipId, newStart, engineStore.dispatch);
	}, [pixelsPerMs, snapEnabled, tracks, segmentHeights, timelineRef, previewState]);

	const flushRef = useRef(flush);
	flushRef.current = flush;

	const scheduleFlush = useCallback(() => {
		if (flushRafRef.current !== null) return;
		flushRafRef.current = requestAnimationFrame(() => flushRef.current());
	}, []);

	const stopAutoScroll = useCallback(() => {
		if (autoScrollRafRef.current !== null) {
			cancelAnimationFrame(autoScrollRafRef.current);
			autoScrollRafRef.current = null;
		}
	}, []);

	const startAutoScroll = useCallback(() => {
		if (autoScrollRafRef.current !== null) return;
		const tick = () => {
			autoScrollRafRef.current = null;
			const el = timelineRef.current;
			if (!sessionRef.current || !el || edgeRef.current === 0) return;
			const max = el.scrollWidth - el.clientWidth;
			el.scrollLeft = Math.min(max, Math.max(0, el.scrollLeft + edgeRef.current * EDGE_SCROLL_STEP_PX));
			flushRef.current();
			autoScrollRafRef.current = requestAnimationFrame(tick);
		};
		autoScrollRafRef.current = requestAnimationFrame(tick);
	}, [timelineRef]);

	const updateEdgeScroll = useCallback((clientX: number) => {
		const el = timelineRef.current;
		if (!el) return;
		const rect = el.getBoundingClientRect();
		let edge: -1 | 0 | 1 = 0;
		if (clientX < rect.left + EDGE_SCROLL_ZONE_PX) edge = -1;
		else if (clientX > rect.right - EDGE_SCROLL_ZONE_PX) edge = 1;
		edgeRef.current = edge;
		if (edge === 0) stopAutoScroll();
		else startAutoScroll();
	}, [timelineRef, startAutoScroll, stopAutoScroll]);

	const resetUi = useCallback(() => {
		setState({ active: false, clipId: null });
		setSnapBoundaryClipId(null);
		snapEngine.clearLock();
		lastAppliedRef.current = null;
		pointerRef.current = null;
		edgeRef.current = 0;
		if (flushRafRef.current !== null) {
			cancelAnimationFrame(flushRafRef.current);
			flushRafRef.current = null;
		}
		stopAutoScroll();
	}, [stopAutoScroll]);

	const beginClipDrag = useCallback(
		(e: { clientX: number; clientY: number }, clipId: string) => {
			const clip = engineStore.getState().clips[clipId];
			if (!clip) return;
			engineStore.beginBatch();
			sessionRef.current = {
				clipId,
				startX: e.clientX,
				startTime: clip.display.from,
				startScrollLeft: timelineRef.current?.scrollLeft ?? 0,
				snapshot: engineStore.getState(),
			};
			pointerRef.current = { x: e.clientX, y: e.clientY };
			lastAppliedRef.current = null;
			didMoveRef.current = false;
			setState({ active: true, clipId });
		},
		[timelineRef],
	);

	const cancelDrag = useCallback(() => {
		const session = sessionRef.current;
		if (!session) return;
		sessionRef.current = null;
		engineStore.cancelBatch(session.snapshot);
		if (previewState.active) trackPreviewManager.collapse();
		resetUi();
	}, [previewState.active, resetUi]);

	const finalizeDrag = useCallback(() => {
		const session = sessionRef.current;
		if (!session) return;
		// Land the very last pointer position before committing.
		if (flushRafRef.current !== null) {
			cancelAnimationFrame(flushRafRef.current);
			flushRafRef.current = null;
		}
		flushRef.current();
		sessionRef.current = null;

		const commands: EditorCommand[] = [];
		let clip = engineStore.getState().clips[session.clipId];
		if (clip && pointerOverPreviewLane(pointerRef.current) && previewState.identity) {
			const identity = previewState.identity;
			const track = createTrack("video", { name: identity.name, order: identity.order });
			const add = addTrack(track);
			const place = moveClip(clip.id, clip.display.from, track.id);
			engineStore.dispatch(add);
			engineStore.dispatch(place);
			commands.push(add, place);
			clip = engineStore.getState().clips[clip.id];
		}

		if (didMoveRef.current && clip) {
			const state = engineStore.getState();
			const movedIds = clip.linkGroupId
				? (getLinkedClipIds(state, clip.id) as string[])
				: [clip.id];
			for (const id of movedIds) {
				const moved = state.clips[id];
				if (moved) commands.push(moveClip(id, moved.display.from, moved.trackId));
			}
			const overwrite = planOverwriteCommands(state, movedIds);
			for (const command of overwrite) engineStore.dispatch(command);
			commands.push(...overwrite);
		}

		engineStore.endBatch("Move clip");
		if (previewState.active) trackPreviewManager.commit();
		resetUi();
		mirrorGestureToNative(commands);
	}, [previewState.active, previewState.identity, resetUi]);

	// Latest-callback refs keep the window listeners bound exactly once per
	// gesture, while always calling into the current props/closures.
	const finalizeRef = useRef(finalizeDrag);
	finalizeRef.current = finalizeDrag;
	const cancelRef = useRef(cancelDrag);
	cancelRef.current = cancelDrag;
	const scheduleRef = useRef(scheduleFlush);
	scheduleRef.current = scheduleFlush;
	const edgeScrollRef = useRef(updateEdgeScroll);
	edgeScrollRef.current = updateEdgeScroll;

	useEffect(() => {
		if (!state.active) return;
		const onMove = (e: MouseEvent) => {
			pointerRef.current = { x: e.clientX, y: e.clientY };
			edgeScrollRef.current(e.clientX);
			scheduleRef.current();
		};
		const onUp = () => finalizeRef.current();
		const onBlur = () => finalizeRef.current();
		const onKeyDown = (e: KeyboardEvent) => {
			if (e.key === "Escape") {
				e.preventDefault();
				e.stopPropagation();
				cancelRef.current();
			}
		};
		window.addEventListener("mousemove", onMove);
		window.addEventListener("mouseup", onUp);
		window.addEventListener("blur", onBlur);
		window.addEventListener("keydown", onKeyDown, true);
		return () => {
			window.removeEventListener("mousemove", onMove);
			window.removeEventListener("mouseup", onUp);
			window.removeEventListener("blur", onBlur);
			window.removeEventListener("keydown", onKeyDown, true);
		};
	}, [state.active]);

	return {
		isDraggingClip: state.active,
		dragClipId: state.clipId,
		snapBoundaryClipId,
		beginClipDrag,
	};
}
