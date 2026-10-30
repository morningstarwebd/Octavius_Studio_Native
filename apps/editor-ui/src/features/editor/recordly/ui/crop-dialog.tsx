"use client";

/**
 * Crop editor dialog for a recording.
 *
 * Draws the whole source as a neutral box and lets the user drag the crop rect
 * (or a corner) instead of typing four sliders. The drag maths live in
 * `recordly/crop-drag.ts`; this component only reports the resulting
 * `cropRegion`, and the section dispatches it through the same
 * `appearanceNativeCommands` path the sliders use, so one drag coalesces into
 * one undo entry and the shared Octavius crop stays in sync.
 */

import React, { useEffect, useRef } from "react";
import { type CropDragMode, applyCropDrag } from "../crop-drag";
import type { CropRegion } from "../types";
import { ActionButton } from "./controls";

interface CropDialogProps {
	open: boolean;
	crop: CropRegion;
	aspectWidth: number;
	aspectHeight: number;
	onChange: (next: CropRegion) => void;
	onClose: () => void;
	/** Dialog heading; defaults to the recording crop copy. */
	title?: string;
	ariaLabel?: string;
	/** Optional content painted under the crop overlay (e.g. the webcam frame). */
	background?: React.ReactNode;
}

const HANDLES: Array<{
	mode: CropDragMode;
	position: React.CSSProperties;
	cursor: string;
}> = [
	{ mode: "nw", position: { left: -6, top: -6 }, cursor: "nwse-resize" },
	{ mode: "ne", position: { right: -6, top: -6 }, cursor: "nesw-resize" },
	{ mode: "sw", position: { left: -6, bottom: -6 }, cursor: "nesw-resize" },
	{ mode: "se", position: { right: -6, bottom: -6 }, cursor: "nwse-resize" },
];

interface CropDrag {
	mode: CropDragMode;
	startX: number;
	startY: number;
	origin: CropRegion;
	width: number;
	height: number;
}

export const CropDialog: React.FC<CropDialogProps> = ({
	open,
	crop,
	aspectWidth,
	aspectHeight,
	onChange,
	onClose,
	title = "Crop recording",
	ariaLabel = "Crop recording",
	background,
}) => {
	const surfaceRef = useRef<HTMLDivElement | null>(null);
	const cropRef = useRef(crop);
	cropRef.current = crop;
	const dragRef = useRef<CropDrag | null>(null);

	useEffect(() => {
		if (!open) return;
		const onKey = (event: KeyboardEvent) => {
			if (event.key === "Escape") onClose();
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [open, onClose]);

	if (!open) return null;

	const ratio =
		aspectWidth > 0 && aspectHeight > 0 ? aspectWidth / aspectHeight : 16 / 9;

	const begin = (
		event: React.PointerEvent<HTMLElement>,
		mode: CropDragMode,
	) => {
		if (event.button !== 0) return;
		const surface = surfaceRef.current;
		if (!surface) return;
		event.preventDefault();
		event.stopPropagation();
		const rect = surface.getBoundingClientRect();
		if (rect.width <= 0 || rect.height <= 0) return;
		surface.setPointerCapture(event.pointerId);
		dragRef.current = {
			mode,
			startX: event.clientX,
			startY: event.clientY,
			origin: cropRef.current,
			width: rect.width,
			height: rect.height,
		};
	};

	const onPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
		const drag = dragRef.current;
		if (!drag) return;
		onChange(
			applyCropDrag(
				drag.origin,
				drag.mode,
				(event.clientX - drag.startX) / drag.width,
				(event.clientY - drag.startY) / drag.height,
			),
		);
	};

	const endDrag = (event: React.PointerEvent<HTMLDivElement>) => {
		if (!dragRef.current) return;
		dragRef.current = null;
		try {
			event.currentTarget.releasePointerCapture(event.pointerId);
		} catch {
			// Capture is already gone (pointercancel); nothing to release.
		}
	};

	return (
		<div
			className="fixed inset-0 z-[80] flex items-center justify-center bg-black/70 p-6"
			onClick={onClose}
		>
			<div
				role="dialog"
				aria-modal="true"
				aria-label={ariaLabel}
				className="w-full max-w-xl rounded-lg border border-border bg-popover p-3 shadow-xl"
				onClick={(event) => event.stopPropagation()}
			>
				<div className="mb-2 flex items-center justify-between gap-2">
					<span className="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
						{title}
					</span>
					<div className="flex gap-1.5">
						<ActionButton
							variant="ghost"
							onClick={() => onChange({ x: 0, y: 0, width: 1, height: 1 })}
						>
							Reset
						</ActionButton>
						<ActionButton onClick={onClose}>Done</ActionButton>
					</div>
				</div>
				<div
					ref={surfaceRef}
					data-crop-surface="true"
					className="relative w-full select-none overflow-hidden rounded border border-border/60 bg-muted/40"
					style={{ aspectRatio: `${ratio}`, touchAction: "none" }}
					onPointerMove={onPointerMove}
					onPointerUp={endDrag}
					onPointerCancel={endDrag}
				>
					{background ? (
						<div className="pointer-events-none absolute inset-0 overflow-hidden">
							{background}
						</div>
					) : null}
					<div
						className="absolute"
						style={{
							left: `${crop.x * 100}%`,
							top: `${crop.y * 100}%`,
							width: `${crop.width * 100}%`,
							height: `${crop.height * 100}%`,
							boxShadow: "0 0 0 9999px rgba(0, 0, 0, 0.55)",
							border: "1px solid rgba(255, 255, 255, 0.9)",
							cursor: "move",
						}}
						onPointerDown={(event) => begin(event, "move")}
					>
						{HANDLES.map((handle) => (
							<div
								key={handle.mode}
								onPointerDown={(event) => begin(event, handle.mode)}
								style={{
									position: "absolute",
									width: 12,
									height: 12,
									borderRadius: 2,
									background: "#ffffff",
									border: "1px solid rgba(0, 0, 0, 0.4)",
									cursor: handle.cursor,
									...handle.position,
								}}
							/>
						))}
					</div>
				</div>
				<p className="mt-2 text-[10px] text-muted-foreground">
					Drag the box to move it; drag a corner to trim. X{" "}
					{Math.round(crop.x * 100)}% · Y {Math.round(crop.y * 100)}% ·{" "}
					{Math.round(crop.width * 100)}% × {Math.round(crop.height * 100)}%
				</p>
			</div>
		</div>
	);
};

export default CropDialog;
