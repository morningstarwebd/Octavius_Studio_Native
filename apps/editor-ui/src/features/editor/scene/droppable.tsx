import { clearDragData, getDragData } from "@/components/shared/drag-data";
import React, { useCallback, useState, useRef } from "react";
import {
	VIDEO_TRANSITIONS,
	isTransitionDisabled,
} from "../data/video-transitions";
import {
	addClip,
	addTrack,
	addUpload as addUploadCmd,
	applyTransition,
} from "../engine/commands";
import {
	dispatchEditorCommand,
	dispatchEditorCommands,
} from "../bridge/dispatch-facade";
import {
	type Clip,
	type Track,
	createTrack,
	engineStore,
	nanoid,
} from "../engine/engine-core";
import { useEngineZoom } from "../engine/engine-provider";
import { selectOrderedTracks } from "../engine/selectors";
import { pxToMs, zoomToPixelsPerMs } from "../engine/time-scale";

enum AcceptedDropTypes {
	IMAGE = "image",
	VIDEO = "video",
	AUDIO = "audio",
	TRANSITION = "transition",
	ADJUSTMENT = "adjustment",
	COLORMATTE = "colormatte",
}

interface DraggedData {
	type: AcceptedDropTypes;
	[key: string]: any;
}

interface DroppableAreaProps {
	children: React.ReactNode;
	className?: string;
	style?: React.CSSProperties;
	onDragStateChange?: (isDragging: boolean) => void;
	id?: string;
}

const useDragAndDrop = (onDragStateChange?: (isDragging: boolean) => void) => {
	const [isPointerInside, setIsPointerInside] = useState(false);
	const [isDraggingOver, setIsDraggingOver] = useState(false);
	const zoom = useEngineZoom();

	const handleDrop = useCallback((draggedData: DraggedData, dropTimeMs = 0) => {
		// ── Transition drop: find adjacent clips, apply transition metadata ──
		if (draggedData.type === "transition") {
			const allClips = Object.values(engineStore.getState().clips) as Clip[];
			const allTracks = selectOrderedTracks(engineStore.getState());

			// Find the two adjacent video clips at the drop point
			// Sort clips by their start time
			const videoClips = allClips
				.filter((c) => c.type !== "audio" && c.type !== "transition")
				.sort((a, b) => a.display.from - b.display.from);

			// Find the clip whose end is closest to (and before) the drop time
			let outgoingClip: Clip | null = null;
			let incomingClip: Clip | null = null;

			for (let i = 0; i < videoClips.length - 1; i++) {
				const current = videoClips[i];
				const next = videoClips[i + 1];
				const junction = current.display.to;

				// Drop is near the junction between two clips
				if (Math.abs(dropTimeMs - junction) < 2000) {
					// 2s tolerance
					outgoingClip = current;
					incomingClip = next;
					break;
				}
			}

			if (!outgoingClip || !incomingClip) {
				console.warn("Transition drop: no adjacent clips found at", dropTimeMs);
				clearDragData();
				return;
			}

			// Get transition metadata from drag data
			const metadata = draggedData.metadata || {};
			const transitionKind =
				metadata.kind || draggedData.id || "ocx-cross-dissolve";
			const durationMs =
				(typeof metadata.duration === "number" ? metadata.duration : 1) * 1000;

			// Disabled FilmImpact categories cannot be applied via scene drop either.
			if (isTransitionDisabled(transitionKind)) {
				clearDragData();
				return;
			}

			// Build default params from the transition definition
			// Look up the transition def to convert select string values to numeric indices
			const transDef = VIDEO_TRANSITIONS.find((t) => t.kind === transitionKind);
			const params: Record<string, number> = {};
			if (metadata.params) {
				Object.entries(metadata.params).forEach(([k, v]) => {
					if (typeof v === "number") {
						params[k] = v;
					} else if (typeof v === "string") {
						// Find the control definition and convert string value to option index
						const ctrl = transDef?.controls.find((c) => c.key === k);
						if (ctrl?.type === "select" && ctrl.options) {
							const idx = ctrl.options.findIndex((o) => o.value === v);
							params[k] = idx >= 0 ? idx : 0;
						} else {
							params[k] = 0;
						}
					} else {
						params[k] = 0;
					}
				});
			}

		// Dispatch the transition command through the ONE facade (Lock 1):
		// local first, native mirror included — so a transition dropped on
		// the monitor is part of the native timeline the renderer draws.
		const applyCmd = applyTransition(
			outgoingClip.id,
			incomingClip.id,
			transitionKind,
			durationMs,
			params,
		);
		void dispatchEditorCommand(applyCmd);

			clearDragData();
			return;
		}

		// ── Regular media drop ──
		const clipId = nanoid();
		const clipType =
			draggedData.type === "audio"
				? "audio"
				: draggedData.type === "image"
					? "image"
					: draggedData.type === "adjustment"
						? "adjustment"
						: draggedData.type === "colormatte"
							? "colormatte"
							: "video";

		// Ensure the upload is registered in the engine store so auto-caption can find it
		if (draggedData.assetId) {
			const existingUploads = engineStore.getState().uploads || [];
			if (!existingUploads.find((u: any) => u.id === draggedData.assetId)) {
				// Through the facade (Lock 1): the local store gets it AND the
				// native store does, so a monitor-dropped asset is registered in
				// Rust too — `octavius_get_media` and auto-caption read Rust.
				void dispatchEditorCommand(
					addUploadCmd({
						id: draggedData.assetId,
						fileName: draggedData.name || "Media",
						filePath: draggedData.src || "",
						fileSize: 0,
						contentType: draggedData.type || "video",
						objectUrl: draggedData.src || "",
						status: "completed",
						progress: 100,
						createdAt: Date.now(),
						duration: draggedData.metadata?.duration,
						width: draggedData.width,
						height: draggedData.height,
						fps: draggedData.fps,
						type: clipType as "video" | "image" | "audio",
					}),
				);
			}
		}

		// Use proper lane allocation (V1/V2/V3, A1/A2/A3)
		const trackType = clipType === "audio" ? "audio" : "video";
		const allTracks = selectOrderedTracks(engineStore.getState());
		const existingTracks = allTracks.filter((t) => t.type === trackType);
		let track;
		let laneIndex = 0;

		if (existingTracks.length > 0) {
			const maxOrder = Math.max(...existingTracks.map((t) => t.order));
			laneIndex = maxOrder + 1;
		}

		track = createTrack(trackType, {
			name: `${trackType.toUpperCase()}${laneIndex + 1}`,
			order: laneIndex,
		});

		const metadata = draggedData.metadata || {};
		const durationSec =
			typeof metadata.duration === "number" ? metadata.duration : 5;
		const durationMs = durationSec * 1000;

		const clip: Clip = {
			id: clipId,
			type: clipType as Clip["type"],
			trackId: track.id,
			name: draggedData.name || clipType,
			display: { from: dropTimeMs, to: dropTimeMs + durationMs },
			trim: { from: 0, to: durationMs },
			transform: {
				x: 0,
				y: 0,
				scaleX: 1,
				scaleY: 1,
				rotate: 0,
				opacity: 1,
				flipX: false,
				flipY: false,
				anchorX: 0.5,
				anchorY: 0.5,
			},
			details: draggedData.details || {},
			appliedEffects: [],
			effectIds: [],
			keyframeIds: [],
			assetId: draggedData.assetId,
			// Soft recovery bounds = full source on drop (may be refined later by Source panel).
			insertionIn: 0,
			insertionOut: durationMs,
		};

		// ONE gesture, ONE ordered batch (`dispatchEditorCommands`): the lane must
		// reach the native store BEFORE the clip that sits on it. Rust's
		// `AddClip` declines a clip whose track does not exist yet, so sending
		// these as two un-awaited mirrors could drop the clip natively while the
		// UI still showed it — a clip the native renderer would never draw.
		void dispatchEditorCommands([addTrack(track), addClip(clip, track.id)]);
	}, []);

	const parseDragData = (
		e: React.DragEvent<HTMLDivElement>,
	): DraggedData | null => {
		try {
			const refData = getDragData();
			if (refData && typeof refData === "object" && refData.type) {
				return refData as DraggedData;
			}

			const transferData = e.dataTransfer?.getData("text/plain");
			if (typeof transferData === "string" && transferData.length > 0) {
				try {
					const parsed = JSON.parse(transferData);
					if (parsed && typeof parsed === "object" && parsed.type) {
						return parsed as DraggedData;
					}
				} catch (parseErr) {
					console.warn("JSON parse failed in droppable:", parseErr);
				}
			}
			return null;
		} catch (error) {
			console.error("Error parsing drag data:", error);
			return null;
		}
	};

	const onDragEnter = useCallback(
		(e: React.DragEvent<HTMLDivElement>) => {
			e.preventDefault();
			try {
				const draggedData = parseDragData(e);
				if (!draggedData) return;
				if (!Object.values(AcceptedDropTypes).includes(draggedData.type))
					return;
				setIsDraggingOver(true);
				setIsPointerInside(true);
				onDragStateChange?.(true);
			} catch (error) {
				console.error("onDragEnter error:", error);
			}
		},
		[onDragStateChange],
	);

	const onDragOver = useCallback(
		(e: React.DragEvent<HTMLDivElement>) => {
			try {
				const draggedData = parseDragData(e);
				if (!draggedData) return;
				if (!Object.values(AcceptedDropTypes).includes(draggedData.type))
					return;
				e.preventDefault();
				if (isPointerInside) {
					setIsDraggingOver(true);
					onDragStateChange?.(true);
				}
			} catch (error) {
				console.error("onDragOver error:", error);
			}
		},
		[isPointerInside, onDragStateChange],
	);

	const onDrop = useCallback(
		(e: React.DragEvent<HTMLDivElement>) => {
			if (!isDraggingOver) return;
			e.preventDefault();
			setIsDraggingOver(false);
			onDragStateChange?.(false);

			const draggedData = parseDragData(e);
			if (!draggedData) {
				clearDragData();
				return;
			}
			if (!Object.values(AcceptedDropTypes).includes(draggedData.type)) {
				clearDragData();
				return;
			}

			const rect = e.currentTarget.getBoundingClientRect();
			const dropX = e.clientX - rect.left;
			const pixelsPerMs = zoomToPixelsPerMs(zoom);
			const dropTimeMs = pxToMs(dropX, pixelsPerMs);

			handleDrop(draggedData, Math.max(0, dropTimeMs));
			clearDragData();
		},
		[isDraggingOver, onDragStateChange, handleDrop, zoom],
	);

	const onDragLeave = useCallback(
		(e: React.DragEvent<HTMLDivElement>) => {
			e.preventDefault();
			if (!e.currentTarget.contains(e.relatedTarget as Node)) {
				setIsDraggingOver(false);
				setIsPointerInside(false);
				onDragStateChange?.(false);
			}
		},
		[onDragStateChange],
	);

	return { onDragEnter, onDragOver, onDrop, onDragLeave, isDraggingOver };
};

export const DroppableArea: React.FC<DroppableAreaProps> = ({
	children,
	className,
	style,
	onDragStateChange,
	id,
}) => {
	const { onDragEnter, onDragOver, onDrop, onDragLeave } =
		useDragAndDrop(onDragStateChange);

	return (
		<div
			id={id}
			onDragEnter={onDragEnter}
			onDrop={onDrop}
			onDragOver={onDragOver}
			onDragLeave={onDragLeave}
			className={className}
			style={style}
			role="region"
			aria-label="Droppable area for images, videos, and audio"
		>
			{children}
		</div>
	);
};
