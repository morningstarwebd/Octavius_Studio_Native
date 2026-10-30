/**
 * Per-frame evaluation results consumed by the preview and export trees.
 *
 * Kept apart from the serialisable clip model in `types.ts`: these values are
 * computed every frame and are never persisted inside `clip.details.recordly`.
 */

import type { CursorClickEffectStyle, CursorType, ZoomFocus } from "./types";

/** Per-frame camera result consumed by preview and export. */
export interface RecordlyCameraFrame {
	active: boolean;
	/** Raw zoom scale of the active region (1 when idle). */
	scale: number;
	/** Eased strength 0..1. */
	strength: number;
	/** Focus in normalised canvas coordinates. */
	focus: ZoomFocus;
	regionId: string | null;
	motionBlur: number;
	/** Transform for a canvas of the given size; renderer-neutral. */
	transform: { scale: number; x: number; y: number };
}

export interface RecordlyCursorFrame {
	visible: boolean;
	/** Normalised recording coordinates. */
	cx: number;
	cy: number;
	/** Rendered cursor height in canvas pixels. */
	scale: number;
	rotation: number;
	cursorType: CursorType;
	hotspot: { x: number; y: number };
	clickEffect: {
		kind: CursorClickEffectStyle;
		progress: number;
		color: string;
		scale: number;
		opacity: number;
	} | null;
}

/** Per-frame result consumed by preview and export. */
export interface RecordlyFrameState {
	camera: RecordlyCameraFrame;
	cursor: RecordlyCursorFrame | null;
}
