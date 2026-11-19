/**
 * Camera evaluation: zoom regions, cursor-follow and spring smoothing.
 *
 * Determinism strategy: the camera track is built once for a clip by stepping
 * the same spring/cursor-follow state the source exporter advances per frame.
 * Preview and export then *sample* the track, so a seek and a continuous play
 * to the same timestamp always agree. The Rust mirror builds the identical
 * track with the same step and constants.
 */

import {
	type CursorFollowState,
	createCursorFollowState,
	stepCursorFollowFocus,
} from "./camera-cursor-follow";
import {
	createSpringState,
	getZoomSpringConfig,
	resetSpringState,
	stepSpringValue,
} from "./spring";
import type {
	CameraSettings,
	CursorSettings,
	RecordlyCameraFrame,
	ZoomFocus,
	ZoomRegion,
} from "./types";
import { findDominantRegion, getZoomScale } from "./zoom-regions";

export {
	recenterFocusWhenCursorLeavesSafeZone,
	stepCursorFollowFocus,
} from "./camera-cursor-follow";

export const CAMERA_TRACK_STEP_MS = 1000 / 60;

export interface CameraGeometry {
	/** Canvas / stage size in pixels. */
	stageWidth: number;
	stageHeight: number;
	/** Mask (cropped video rect) in stage pixels. */
	maskX: number;
	maskY: number;
	maskWidth: number;
	maskHeight: number;
}

export const DEFAULT_CAMERA_GEOMETRY: CameraGeometry = {
	stageWidth: 1920,
	stageHeight: 1080,
	maskX: 0,
	maskY: 0,
	maskWidth: 1920,
	maskHeight: 1080,
};

export const IDLE_CAMERA: RecordlyCameraFrame = {
	active: false,
	scale: 1,
	strength: 0,
	focus: { cx: 0.5, cy: 0.5 },
	regionId: null,
	motionBlur: 0,
	transform: { scale: 1, x: 0, y: 0 },
};

/** Screen-space transform for a zoom camera, matching the source geometry. */
export function computeZoomTransform(
	geometry: CameraGeometry,
	zoomScale: number,
	zoomProgress: number,
	focus: ZoomFocus,
): { scale: number; x: number; y: number } {
	if (
		geometry.stageWidth <= 0 ||
		geometry.stageHeight <= 0 ||
		geometry.maskWidth <= 0 ||
		geometry.maskHeight <= 0
	) {
		return { scale: 1, x: 0, y: 0 };
	}

	const progress = Math.min(1, Math.max(0, zoomProgress));
	const focusPxX = geometry.maskX + focus.cx * geometry.maskWidth;
	const focusPxY = geometry.maskY + focus.cy * geometry.maskHeight;
	const centerX = geometry.stageWidth / 2;
	const centerY = geometry.stageHeight / 2;
	const scale = 1 + (zoomScale - 1) * progress;
	const finalX = centerX - focusPxX * zoomScale;
	const finalY = centerY - focusPxY * zoomScale;

	return { scale, x: finalX * progress, y: finalY * progress };
}

export function computeFocusFromTransform(
	geometry: CameraGeometry,
	zoomScale: number,
	x: number,
	y: number,
): ZoomFocus {
	if (
		geometry.stageWidth <= 0 ||
		geometry.stageHeight <= 0 ||
		geometry.maskWidth <= 0 ||
		geometry.maskHeight <= 0 ||
		zoomScale <= 0
	) {
		return { cx: 0.5, cy: 0.5 };
	}
	const focusPxX = (geometry.stageWidth / 2 - x) / zoomScale;
	const focusPxY = (geometry.stageHeight / 2 - y) / zoomScale;
	return {
		cx: (focusPxX - geometry.maskX) / geometry.maskWidth,
		cy: (focusPxY - geometry.maskY) / geometry.maskHeight,
	};
}

interface SceneZoomTarget {
	region: ZoomRegion | null;
	scale: number;
	focus: ZoomFocus;
	progress: number;
}

function resolveSceneZoomTarget(
	camera: CameraSettings,
	cursor: Pick<CursorSettings, "telemetry" | "loop">,
	timeMs: number,
	followState: CursorFollowState,
): SceneZoomTarget {
	const dominant = findDominantRegion(camera.regions, timeMs, camera);
	if (!dominant.region || dominant.strength <= 0) {
		return { region: null, scale: 1, focus: { cx: 0.5, cy: 0.5 }, progress: 0 };
	}

	const region = dominant.region;
	const scale = dominant.blendedScale ?? getZoomScale(region);
	const followActive =
		camera.cursorFollow &&
		!camera.classicMode &&
		region.mode !== "manual" &&
		cursor.telemetry.length > 0;

	const focus = followActive
		? stepCursorFollowFocus(
				followState,
				cursor.telemetry,
				timeMs,
				scale,
				dominant.strength,
				region.focus,
				cursor.loop,
			)
		: region.focus;

	return { region, scale, focus, progress: dominant.strength };
}

export interface CameraTrack {
	stepMs: number;
	/** Total number of samples (inclusive of t=0). */
	count: number;
	scale: Float32Array;
	x: Float32Array;
	y: Float32Array;
	focusX: Float32Array;
	focusY: Float32Array;
	strength: Float32Array;
	zoom: Float32Array;
	regionIndex: Int32Array;
	regionIds: string[];
	motionBlur: number;
	geometry: CameraGeometry;
}

/**
 * Build the deterministic camera track for a clip.
 *
 * The loop advances exactly like a sequential export: one sample per 1/60s of
 * source time, springs advanced by the same delta, cursor-follow state carried
 * forward. Seeking therefore only changes which sample is read.
 */
export function buildCameraTrack(
	camera: CameraSettings,
	cursor: Pick<CursorSettings, "telemetry" | "loop">,
	durationMs: number,
	geometry: CameraGeometry = DEFAULT_CAMERA_GEOMETRY,
): CameraTrack {
	const totalMs = Math.max(0, Math.round(durationMs));
	const count = Math.floor(totalMs / CAMERA_TRACK_STEP_MS) + 1;
	const track: CameraTrack = {
		stepMs: CAMERA_TRACK_STEP_MS,
		count,
		scale: new Float32Array(count),
		x: new Float32Array(count),
		y: new Float32Array(count),
		focusX: new Float32Array(count),
		focusY: new Float32Array(count),
		strength: new Float32Array(count),
		zoom: new Float32Array(count),
		regionIndex: new Int32Array(count).fill(-1),
		regionIds: camera.regions.map((region) => region.id),
		motionBlur: camera.zoomMotionBlur,
		geometry,
	};

	const followState = createCursorFollowState();
	const springScale = createSpringState(1);
	const springX = createSpringState(0);
	const springY = createSpringState(0);
	const springConfig = getZoomSpringConfig(
		camera.zoomSmoothness,
		camera.spring,
	);

	for (let index = 0; index < count; index += 1) {
		const timeMs = index * CAMERA_TRACK_STEP_MS;
		const target = resolveSceneZoomTarget(camera, cursor, timeMs, followState);
		const projected = computeZoomTransform(
			geometry,
			target.scale,
			target.progress,
			target.focus,
		);

		let applied = projected;
		if (camera.classicMode) {
			resetSpringState(springScale, projected.scale);
			resetSpringState(springX, projected.x);
			resetSpringState(springY, projected.y);
		} else {
			const deltaMs = index === 0 ? CAMERA_TRACK_STEP_MS : CAMERA_TRACK_STEP_MS;
			applied = {
				scale: stepSpringValue(
					springScale,
					projected.scale,
					deltaMs,
					springConfig,
				),
				x: stepSpringValue(springX, projected.x, deltaMs, springConfig),
				y: stepSpringValue(springY, projected.y, deltaMs, springConfig),
			};
		}

		track.scale[index] = applied.scale;
		track.x[index] = applied.x;
		track.y[index] = applied.y;
		track.focusX[index] = target.focus.cx;
		track.focusY[index] = target.focus.cy;
		track.strength[index] = target.progress;
		track.zoom[index] = target.scale;
		track.regionIndex[index] = target.region
			? track.regionIds.indexOf(target.region.id)
			: -1;
	}

	return track;
}

function lerp(a: number, b: number, t: number): number {
	return a + (b - a) * t;
}

/** Sample a camera track at an arbitrary source time. */
export function sampleCameraTrack(
	track: CameraTrack,
	timeMs: number,
): RecordlyCameraFrame {
	if (track.count === 0) return IDLE_CAMERA;
	const position = Math.max(0, timeMs) / track.stepMs;
	const lower = Math.min(track.count - 1, Math.floor(position));
	const upper = Math.min(track.count - 1, lower + 1);
	const t = Math.min(1, Math.max(0, position - lower));

	const strength = lerp(track.strength[lower], track.strength[upper], t);
	const zoom = lerp(track.zoom[lower], track.zoom[upper], t);
	const regionIndex = strength > 0 ? track.regionIndex[lower] : -1;

	return {
		active: strength > 0,
		scale: zoom,
		strength,
		focus: {
			cx: lerp(track.focusX[lower], track.focusX[upper], t),
			cy: lerp(track.focusY[lower], track.focusY[upper], t),
		},
		regionId: regionIndex >= 0 ? (track.regionIds[regionIndex] ?? null) : null,
		motionBlur: strength > 0 ? track.motionBlur : 0,
		transform: {
			scale: lerp(track.scale[lower], track.scale[upper], t),
			x: lerp(track.x[lower], track.x[upper], t),
			y: lerp(track.y[lower], track.y[upper], t),
		},
	};
}

/** Convenience wrapper: build once, sample many. */
export function evaluateCameraAt(
	camera: CameraSettings,
	cursor: Pick<CursorSettings, "telemetry" | "loop">,
	durationMs: number,
	timeMs: number,
	geometry: CameraGeometry = DEFAULT_CAMERA_GEOMETRY,
): RecordlyCameraFrame {
	// A recording that generated transform keyframes owns camera motion; the
	// track must stay idle or the same zoom is applied twice in TS previews.
	if (camera.keyframesDriven) return IDLE_CAMERA;
	return sampleCameraTrack(
		buildCameraTrack(camera, cursor, durationMs, geometry),
		timeMs,
	);
}

export { clampFocusToScale } from "./zoom-regions";
