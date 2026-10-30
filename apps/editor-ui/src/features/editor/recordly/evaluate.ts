/**
 * Shared per-frame evaluation for the screen-recording overlay.
 *
 * This is the single TypeScript entry point used by the browser preview and by
 * parity tests. It is pure: given clip data, geometry and a source timestamp it
 * always returns the same frame. The native renderer mirrors this contract.
 */

import {
	type CameraGeometry,
	type CameraTrack,
	DEFAULT_CAMERA_GEOMETRY,
	IDLE_CAMERA,
	buildCameraTrack,
	sampleCameraTrack,
} from "./camera";
import { evaluateCursor } from "./cursor";
import { getCursorShape } from "./cursor-shapes";
import type {
	RecordlyClipData,
	RecordlyCursorFrame,
	RecordlyFrameState,
} from "./types";

export interface RecordlyEvaluatorOptions {
	geometry?: CameraGeometry;
	/** Width used to scale cursor size; defaults to the mask width. */
	viewportWidth?: number;
	/** Pre-built track for repeated sampling. */
	cameraTrack?: CameraTrack;
}

export interface RecordlyEvaluator {
	readonly track: CameraTrack;
	readonly stepMs: number;
	evaluate(timeMs: number): RecordlyFrameState;
}

function isIdentityCrop(crop: {
	x: number;
	y: number;
	width: number;
	height: number;
}): boolean {
	return crop.x <= 0 && crop.y <= 0 && crop.width >= 1 && crop.height >= 1;
}

function projectCursorThroughCrop(
	cx: number,
	cy: number,
	crop: { x: number; y: number; width: number; height: number },
): { cx: number; cy: number; visible: boolean } {
	if (isIdentityCrop(crop) || crop.width <= 0 || crop.height <= 0) {
		return { cx, cy, visible: true };
	}
	const projectedX = (cx - crop.x) / crop.width;
	const projectedY = (cy - crop.y) / crop.height;
	const epsilon = 1e-6;
	return {
		cx: projectedX,
		cy: projectedY,
		visible:
			projectedX >= -epsilon &&
			projectedX <= 1 + epsilon &&
			projectedY >= -epsilon &&
			projectedY <= 1 + epsilon,
	};
}

function evaluateCursorFrame(
	data: RecordlyClipData,
	timeMs: number,
	viewportWidth: number,
): RecordlyCursorFrame | null {
	if (!data.enabled || !data.cursor.enabled) return null;
	const raw = evaluateCursor(data.cursor, timeMs, viewportWidth, viewportWidth);
	if (!raw) return null;

	const projected = projectCursorThroughCrop(
		raw.cx,
		raw.cy,
		data.appearance.cropRegion,
	);
	if (!projected.visible) return null;

	const shape = getCursorShape(data.cursor.style, raw.cursorType);
	return {
		visible: true,
		cx: projected.cx,
		cy: projected.cy,
		scale: raw.scale,
		rotation: raw.rotation,
		cursorType: raw.cursorType,
		hotspot: shape.hotspot,
		clickEffect: raw.clickEffect,
	};
}

export function createRecordlyEvaluator(
	data: RecordlyClipData,
	durationMs: number,
	options: RecordlyEvaluatorOptions = {},
): RecordlyEvaluator {
	const geometry = options.geometry ?? DEFAULT_CAMERA_GEOMETRY;
	const track =
		options.cameraTrack ??
		buildCameraTrack(data.camera, data.cursor, durationMs, geometry);
	const viewportWidth = options.viewportWidth ?? geometry.maskWidth;

	return {
		track,
		stepMs: track.stepMs,
		evaluate(timeMs: number): RecordlyFrameState {
			const camera = data.enabled
				? sampleCameraTrack(track, timeMs)
				: IDLE_CAMERA;
			return {
				camera,
				cursor: evaluateCursorFrame(data, timeMs, viewportWidth),
			};
		},
	};
}

export function evaluateRecordlyFrame(
	data: RecordlyClipData,
	timeMs: number,
	durationMs: number,
	options: RecordlyEvaluatorOptions = {},
): RecordlyFrameState {
	return createRecordlyEvaluator(data, durationMs, options).evaluate(timeMs);
}
