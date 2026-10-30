/**
 * Presets: cursor-motion presets and user "save current look" snapshots.
 *
 * A preset is a serialisable value applied through the same clip command path
 * as manual edits. It is never a live reference to editor state.
 */

import {
	DEFAULT_ZOOM_IN_DURATION_MS,
	DEFAULT_ZOOM_OUT_DURATION_MS,
	ZOOM_DEPTH_SCALES,
} from "./defaults";
import type {
	AppearanceSettings,
	AutoCaptionSettings,
	CameraSettings,
	CursorSettings,
	RecordlyClipData,
	WebcamOverlaySettings,
	ZoomDepth,
} from "./types";

export type CursorMotionPresetId = "focused" | "smooth";

export interface CursorMotionPreset {
	id: CursorMotionPresetId;
	label: string;
	zoomSmoothness: number;
	zoomInDurationMs: number;
	zoomOutDurationMs: number;
	cursorSize: number;
	cursorSmoothing: number;
	cursorSpringStiffnessMultiplier: number;
	cursorSpringDampingMultiplier: number;
	cursorSpringMassMultiplier: number;
	cursorClickBounce: number;
	cursorClickBounceDuration: number;
}

const SHARED_CURSOR_PRESET_VALUES = {
	cursorSize: 2.5,
	cursorSmoothing: 0.67,
	cursorSpringMassMultiplier: 1.29,
	cursorClickBounce: 2,
	cursorClickBounceDuration: 350,
} as const;

export const CURSOR_MOTION_PRESETS: Record<
	CursorMotionPresetId,
	CursorMotionPreset
> = {
	focused: {
		id: "focused",
		label: "Focused",
		zoomSmoothness: 0.5,
		zoomInDurationMs: 200,
		zoomOutDurationMs: 200,
		...SHARED_CURSOR_PRESET_VALUES,
		cursorSpringStiffnessMultiplier: 1.35,
		cursorSpringDampingMultiplier: 0.79,
	},
	smooth: {
		id: "smooth",
		label: "Smooth",
		zoomSmoothness: 0.5,
		zoomInDurationMs: DEFAULT_ZOOM_IN_DURATION_MS,
		zoomOutDurationMs: DEFAULT_ZOOM_OUT_DURATION_MS,
		...SHARED_CURSOR_PRESET_VALUES,
		cursorSpringStiffnessMultiplier: 0.92,
		cursorSpringDampingMultiplier: 1.36,
	},
};

export interface CursorMotionPresetSelectionInput {
	zoomInDurationMs: number;
	zoomOutDurationMs: number;
	cursorSize: number;
	cursorSmoothing: number;
	cursorSpringStiffnessMultiplier: number;
	cursorSpringDampingMultiplier: number;
	cursorSpringMassMultiplier: number;
	cursorClickBounce: number;
	cursorClickBounceDuration: number;
}

export function getMatchingCursorMotionPresetId(
	values: CursorMotionPresetSelectionInput,
): CursorMotionPresetId | null {
	for (const presetId of Object.keys(
		CURSOR_MOTION_PRESETS,
	) as CursorMotionPresetId[]) {
		const preset = CURSOR_MOTION_PRESETS[presetId];
		if (
			preset.zoomInDurationMs === values.zoomInDurationMs &&
			preset.zoomOutDurationMs === values.zoomOutDurationMs &&
			preset.cursorSize === values.cursorSize &&
			preset.cursorSmoothing === values.cursorSmoothing &&
			preset.cursorSpringStiffnessMultiplier ===
				values.cursorSpringStiffnessMultiplier &&
			preset.cursorSpringDampingMultiplier ===
				values.cursorSpringDampingMultiplier &&
			preset.cursorSpringMassMultiplier === values.cursorSpringMassMultiplier &&
			preset.cursorClickBounce === values.cursorClickBounce &&
			preset.cursorClickBounceDuration === values.cursorClickBounceDuration
		) {
			return presetId;
		}
	}
	return null;
}

export function resolveCursorMotionPresetId(
	values: CursorMotionPresetSelectionInput,
	fallback: CursorMotionPresetId = "focused",
): CursorMotionPresetId {
	return getMatchingCursorMotionPresetId(values) ?? fallback;
}

/** Apply a cursor-motion preset to camera + cursor settings (pure). */
export function applyCursorMotionPreset(
	camera: CameraSettings,
	cursor: CursorSettings,
	presetId: CursorMotionPresetId,
): { camera: CameraSettings; cursor: CursorSettings } {
	const preset = CURSOR_MOTION_PRESETS[presetId];
	return {
		camera: {
			...camera,
			zoomSmoothness: preset.zoomSmoothness,
			zoomInDurationMs: preset.zoomInDurationMs,
			zoomOutDurationMs: preset.zoomOutDurationMs,
		},
		cursor: {
			...cursor,
			size: preset.cursorSize,
			smoothing: preset.cursorSmoothing,
			clickBounce: preset.cursorClickBounce,
			clickBounceDuration: preset.cursorClickBounceDuration,
			spring: {
				...cursor.spring,
				stiffnessMultiplier: preset.cursorSpringStiffnessMultiplier,
				dampingMultiplier: preset.cursorSpringDampingMultiplier,
				massMultiplier: preset.cursorSpringMassMultiplier,
			},
		},
	};
}

export interface ZoomPreset {
	depth: ZoomDepth;
	scale: number;
	label: string;
}

export const ZOOM_PRESETS: ZoomPreset[] = (
	Object.keys(ZOOM_DEPTH_SCALES) as unknown as string[]
)
	.map((key) => Number(key) as ZoomDepth)
	.sort((a, b) => a - b)
	.map((depth) => ({
		depth,
		scale: ZOOM_DEPTH_SCALES[depth],
		label: `${ZOOM_DEPTH_SCALES[depth]}×`,
	}));

export function matchZoomPresetDepth(scale: number): ZoomDepth | null {
	for (const depth of Object.keys(ZOOM_DEPTH_SCALES) as unknown as string[]) {
		const key = Number(depth) as ZoomDepth;
		if (Math.abs(ZOOM_DEPTH_SCALES[key] - scale) < 1e-6) return key;
	}
	return null;
}

/**
 * Snapshot of every persisted "look" control. Zoom regions, annotations,
 * telemetry and asset paths are intentionally excluded: a preset changes the
 * treatment, not the content.
 */
export interface RecordlyPresetSnapshot {
	wallpaper: string;
	shadowIntensity: number;
	backgroundBlur: number;
	borderRadius: number;
	padding: AppearanceSettings["padding"];
	cropRegion: AppearanceSettings["cropRegion"];
	aspectRatio: AppearanceSettings["aspectRatio"];
	connectZooms: boolean;
	zoomInDurationMs: number;
	zoomInOverlapMs: number;
	zoomOutDurationMs: number;
	connectedZoomGapMs: number;
	connectedZoomDurationMs: number;
	zoomInEasing: CameraSettings["zoomInEasing"];
	zoomOutEasing: CameraSettings["zoomOutEasing"];
	connectedZoomEasing: CameraSettings["connectedZoomEasing"];
	zoomMotionBlur: number;
	zoomMotionBlurTuning: CameraSettings["zoomMotionBlurTuning"];
	cameraSpring: CameraSettings["spring"];
	cursorEnabled: boolean;
	loopCursor: boolean;
	cursorStyle: CursorSettings["style"];
	cursorSize: number;
	cursorSmoothing: number;
	cursorSpring: CursorSettings["spring"];
	cursorMotionBlur: number;
	cursorClickEffect: CursorSettings["clickEffect"];
	cursorClickEffectColor: string;
	cursorClickEffectScale: number;
	cursorClickEffectOpacity: number;
	cursorClickEffectDurationMs: number;
	cursorClickBounce: number;
	cursorClickBounceDuration: number;
	cursorSway: number;
	webcam: Omit<WebcamOverlaySettings, "sourcePath" | "visibleRanges">;
	autoCaptionSettings: AutoCaptionSettings;
}

export interface RecordlyPreset {
	id: string;
	name: string;
	createdAt: string;
	updatedAt: string;
	snapshot: RecordlyPresetSnapshot;
}

export function capturePresetSnapshot(
	data: RecordlyClipData,
): RecordlyPresetSnapshot {
	const {
		sourcePath: _sourcePath,
		visibleRanges: _visibleRanges,
		...webcam
	} = data.webcam;
	return {
		wallpaper: data.appearance.wallpaper,
		shadowIntensity: data.appearance.shadowIntensity,
		backgroundBlur: data.appearance.backgroundBlur,
		borderRadius: data.appearance.borderRadius,
		padding: { ...data.appearance.padding },
		cropRegion: { ...data.appearance.cropRegion },
		aspectRatio: data.appearance.aspectRatio,
		connectZooms: data.camera.connectZooms,
		zoomInDurationMs: data.camera.zoomInDurationMs,
		zoomInOverlapMs: data.camera.zoomInOverlapMs,
		zoomOutDurationMs: data.camera.zoomOutDurationMs,
		connectedZoomGapMs: data.camera.connectedZoomGapMs,
		connectedZoomDurationMs: data.camera.connectedZoomDurationMs,
		zoomInEasing: data.camera.zoomInEasing,
		zoomOutEasing: data.camera.zoomOutEasing,
		connectedZoomEasing: data.camera.connectedZoomEasing,
		zoomMotionBlur: data.camera.zoomMotionBlur,
		zoomMotionBlurTuning: { ...data.camera.zoomMotionBlurTuning },
		cameraSpring: { ...data.camera.spring },
		cursorEnabled: data.cursor.enabled,
		loopCursor: data.cursor.loop,
		cursorStyle: data.cursor.style,
		cursorSize: data.cursor.size,
		cursorSmoothing: data.cursor.smoothing,
		cursorSpring: { ...data.cursor.spring },
		cursorMotionBlur: data.cursor.motionBlur,
		cursorClickEffect: data.cursor.clickEffect,
		cursorClickEffectColor: data.cursor.clickEffectColor,
		cursorClickEffectScale: data.cursor.clickEffectScale,
		cursorClickEffectOpacity: data.cursor.clickEffectOpacity,
		cursorClickEffectDurationMs: data.cursor.clickEffectDurationMs,
		cursorClickBounce: data.cursor.clickBounce,
		cursorClickBounceDuration: data.cursor.clickBounceDuration,
		cursorSway: data.cursor.sway,
		webcam,
		autoCaptionSettings: { ...data.captions.settings },
	};
}

export function applyPresetSnapshot(
	data: RecordlyClipData,
	snapshot: RecordlyPresetSnapshot,
): RecordlyClipData {
	return {
		...data,
		appearance: {
			...data.appearance,
			wallpaper: snapshot.wallpaper,
			shadowIntensity: snapshot.shadowIntensity,
			backgroundBlur: snapshot.backgroundBlur,
			borderRadius: snapshot.borderRadius,
			padding: { ...snapshot.padding },
			cropRegion: { ...snapshot.cropRegion },
			aspectRatio: snapshot.aspectRatio,
		},
		camera: {
			...data.camera,
			connectZooms: snapshot.connectZooms,
			zoomInDurationMs: snapshot.zoomInDurationMs,
			zoomInOverlapMs: snapshot.zoomInOverlapMs,
			zoomOutDurationMs: snapshot.zoomOutDurationMs,
			connectedZoomGapMs: snapshot.connectedZoomGapMs,
			connectedZoomDurationMs: snapshot.connectedZoomDurationMs,
			zoomInEasing: snapshot.zoomInEasing,
			zoomOutEasing: snapshot.zoomOutEasing,
			connectedZoomEasing: snapshot.connectedZoomEasing,
			zoomMotionBlur: snapshot.zoomMotionBlur,
			zoomMotionBlurTuning: { ...snapshot.zoomMotionBlurTuning },
			spring: { ...snapshot.cameraSpring },
		},
		cursor: {
			...data.cursor,
			enabled: snapshot.cursorEnabled,
			loop: snapshot.loopCursor,
			style: snapshot.cursorStyle,
			size: snapshot.cursorSize,
			smoothing: snapshot.cursorSmoothing,
			spring: { ...snapshot.cursorSpring },
			motionBlur: snapshot.cursorMotionBlur,
			clickEffect: snapshot.cursorClickEffect,
			clickEffectColor: snapshot.cursorClickEffectColor,
			clickEffectScale: snapshot.cursorClickEffectScale,
			clickEffectOpacity: snapshot.cursorClickEffectOpacity,
			clickEffectDurationMs: snapshot.cursorClickEffectDurationMs,
			clickBounce: snapshot.cursorClickBounce,
			clickBounceDuration: snapshot.cursorClickBounceDuration,
			sway: snapshot.cursorSway,
		},
		webcam: {
			...data.webcam,
			...snapshot.webcam,
			sourcePath: data.webcam.sourcePath,
			visibleRanges: data.webcam.visibleRanges,
		},
		captions: {
			...data.captions,
			settings: { ...snapshot.autoCaptionSettings },
		},
	};
}

export function createPreset(
	name: string,
	snapshot: RecordlyPresetSnapshot,
	id?: string,
): RecordlyPreset {
	const timestamp = new Date().toISOString();
	return {
		id: id ?? globalThis.crypto?.randomUUID?.() ?? `preset-${Date.now()}`,
		name: name.trim().replace(/\s+/g, " ") || "Preset",
		createdAt: timestamp,
		updatedAt: timestamp,
		snapshot,
	};
}

export function serializePresetSnapshot(
	snapshot: RecordlyPresetSnapshot,
): string {
	return JSON.stringify(snapshot);
}
