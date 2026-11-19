/**
 * Documented numeric defaults for the screen-recording subsystem.
 *
 * These values are part of the behaviour contract: changing one changes the
 * rendered result. Keep the Rust mirror (`recordly/types.rs`) in sync.
 */

import type {
	AnnotationTextStyle,
	AppearanceSettings,
	AutoCaptionSettings,
	CameraSettings,
	CursorSettings,
	CursorSpringTuning,
	FigureData,
	PlaybackSpeed,
	WebcamOverlaySettings,
	ZoomDepth,
	ZoomMotionBlurTuning,
	ZoomTransitionEasing,
} from "./types";

export const DEFAULT_CURSOR_SIZE = 3.0;
export const DEFAULT_CURSOR_SMOOTHING = 0.67;
export const DEFAULT_CURSOR_MOTION_BLUR = 0.6;
export const DEFAULT_CURSOR_CLICK_BOUNCE = 2;
export const DEFAULT_CURSOR_CLICK_BOUNCE_DURATION = 350;
export const DEFAULT_CURSOR_SWAY = 0.4;

export const DEFAULT_ZOOM_SMOOTHNESS = 0.5;
export const DEFAULT_ZOOM_MOTION_BLUR = 0.35;
export const DEFAULT_ZOOM_IN_DURATION_MS = 1522.575;
export const DEFAULT_ZOOM_IN_OVERLAP_MS = 500;
export const DEFAULT_ZOOM_OUT_DURATION_MS = 1015.05;
export const DEFAULT_CONNECTED_ZOOM_GAP_MS = 1500;
export const DEFAULT_CONNECTED_ZOOM_DURATION_MS = 1000;

export const DEFAULT_ZOOM_IN_EASING: ZoomTransitionEasing = "recordly";
export const DEFAULT_ZOOM_OUT_EASING: ZoomTransitionEasing = "recordly";
export const DEFAULT_CONNECTED_ZOOM_EASING: ZoomTransitionEasing = "glide";

export const DEFAULT_ZOOM_MOTION_BLUR_TUNING: ZoomMotionBlurTuning = {
	panVelocityThreshold: 0,
	zoomVelocityThreshold: 0,
	maxDirectionalBlurPx: 41.8,
	maxRadialBlurStrength: 1,
	panResponsePerSecond: 11,
	zoomResponsePerSecond: 9,
	zoomSafeZoneRadiusPx: 6,
};

export const DEFAULT_CURSOR_STYLE = "tahoe";
export const DEFAULT_CURSOR_CLICK_EFFECT = "none";
export const DEFAULT_CURSOR_CLICK_EFFECT_COLOR = "#2563EB";
export const DEFAULT_CURSOR_CLICK_EFFECT_SCALE = 1;
export const DEFAULT_CURSOR_CLICK_EFFECT_OPACITY = 1;
export const DEFAULT_CURSOR_CLICK_EFFECT_DURATION_MS = 600;

export const DEFAULT_WEBCAM_SIZE = 40;
export const DEFAULT_WEBCAM_REACT_TO_ZOOM = true;
export const DEFAULT_WEBCAM_ROUNDNESS = 100;
export const DEFAULT_WEBCAM_SHADOW = 0.3;
export const DEFAULT_WEBCAM_MARGIN = 24;
export const DEFAULT_WEBCAM_TIME_OFFSET_MS = 0;
export const MIN_WEBCAM_OVERLAY_SIZE_PX = 56;
export const WEBCAM_REFERENCE_VIEWPORT_WIDTH = 1920;
export const WEBCAM_REFERENCE_VIEWPORT_HEIGHT = 1080;

export const DEFAULT_ANNOTATION_POSITION = { x: 50, y: 50 };
export const DEFAULT_ANNOTATION_SIZE = { width: 30, height: 20 };
export const BLUR_ANNOTATION_STRENGTH = 20;
export const BASE_PREVIEW_WIDTH = 1920;
export const BASE_PREVIEW_HEIGHT = 1080;
export const ADVANCED_VERTICAL_PADDING_MAX = 250;
export const PADDING_SCALE_FACTOR = 0.2;

export const DEFAULT_ANNOTATION_FONT_FAMILY =
	'"SF Pro Display", "SF Pro Text", "Helvetica Neue", sans-serif';
export const DEFAULT_CAPTION_FONT_FAMILY =
	'"SF Pro Text", "SF Pro Display", "Helvetica Neue", sans-serif';

export const DEFAULT_ANNOTATION_STYLE: AnnotationTextStyle = {
	color: "#ffffff",
	backgroundColor: "transparent",
	fontSize: 32,
	fontFamily: DEFAULT_ANNOTATION_FONT_FAMILY,
	fontWeight: "bold",
	fontStyle: "normal",
	textDecoration: "none",
	textAlign: "center",
	borderRadius: 8,
};

export const DEFAULT_FIGURE_DATA: FigureData = {
	arrowDirection: "right",
	color: "#2563EB",
	strokeWidth: 4,
};

export const DEFAULT_CROP_REGION = { x: 0, y: 0, width: 1, height: 1 };

export const DEFAULT_PADDING = {
	top: 20,
	bottom: 20,
	left: 20,
	right: 20,
	linked: true,
};

export const ZOOM_DEPTH_SCALES: Record<ZoomDepth, number> = {
	1: 1.25,
	2: 1.5,
	3: 1.8,
	4: 2.2,
	5: 3.5,
	6: 5.0,
};

export const DEFAULT_ZOOM_DEPTH: ZoomDepth = 3;
export const DEFAULT_AUTO_ZOOM_DEPTH: ZoomDepth = DEFAULT_ZOOM_DEPTH;

export const SPEED_OPTIONS: Array<{ speed: PlaybackSpeed; label: string }> = [
	{ speed: 0.25, label: "0.25×" },
	{ speed: 0.5, label: "0.5×" },
	{ speed: 0.75, label: "0.75×" },
	{ speed: 1.25, label: "1.25×" },
	{ speed: 1.5, label: "1.5×" },
	{ speed: 1.75, label: "1.75×" },
	{ speed: 2, label: "2×" },
];

export const DEFAULT_PLAYBACK_SPEED: PlaybackSpeed = 1.5;

export const DEFAULT_CURSOR_SPRING: CursorSpringTuning = {
	stiffnessMultiplier: 1,
	dampingMultiplier: 1,
	massMultiplier: 1,
};

export const DEFAULT_CAMERA_SPRING: CursorSpringTuning = {
	stiffnessMultiplier: 1,
	dampingMultiplier: 1.13,
	massMultiplier: 1.12,
};

export const DEFAULT_AUTO_CAPTION_SETTINGS: AutoCaptionSettings = {
	enabled: false,
	timelineQuickAdd: true,
	language: "auto",
	fontFamily: DEFAULT_CAPTION_FONT_FAMILY,
	fontSize: 30,
	bottomOffset: 3,
	maxWidth: 62,
	maxRows: 1,
	animationStyle: "fade",
	boxRadius: 17.5,
	textColor: "#FFFFFF",
	inactiveTextColor: "#A3A3A3",
	backgroundOpacity: 0.9,
};

export const DEFAULT_WEBCAM_OVERLAY: WebcamOverlaySettings = {
	enabled: false,
	sourcePath: null,
	timeOffsetMs: DEFAULT_WEBCAM_TIME_OFFSET_MS,
	mirror: true,
	cropRegion: { x: 0, y: 0, width: 1, height: 1 },
	corner: "bottom-right",
	positionPreset: "bottom-right",
	positionX: 1,
	positionY: 1,
	size: DEFAULT_WEBCAM_SIZE,
	width: DEFAULT_WEBCAM_SIZE,
	height: DEFAULT_WEBCAM_SIZE,
	reactToZoom: DEFAULT_WEBCAM_REACT_TO_ZOOM,
	roundness: DEFAULT_WEBCAM_ROUNDNESS,
	shadow: DEFAULT_WEBCAM_SHADOW,
	margin: DEFAULT_WEBCAM_MARGIN,
};

export const DEFAULT_APPEARANCE: AppearanceSettings = {
	wallpaper: "color:#0B0B0F",
	shadowIntensity: 0.67,
	backgroundBlur: 0,
	borderRadius: 12,
	padding: DEFAULT_PADDING,
	cropRegion: DEFAULT_CROP_REGION,
	aspectRatio: "native",
	removeBackground: false,
};

export const DEFAULT_CAMERA: CameraSettings = {
	connectZooms: true,
	zoomInDurationMs: DEFAULT_ZOOM_IN_DURATION_MS,
	zoomInOverlapMs: DEFAULT_ZOOM_IN_OVERLAP_MS,
	zoomOutDurationMs: DEFAULT_ZOOM_OUT_DURATION_MS,
	connectedZoomGapMs: DEFAULT_CONNECTED_ZOOM_GAP_MS,
	connectedZoomDurationMs: DEFAULT_CONNECTED_ZOOM_DURATION_MS,
	zoomInEasing: DEFAULT_ZOOM_IN_EASING,
	zoomOutEasing: DEFAULT_ZOOM_OUT_EASING,
	connectedZoomEasing: DEFAULT_CONNECTED_ZOOM_EASING,
	zoomSmoothness: DEFAULT_ZOOM_SMOOTHNESS,
	zoomMotionBlur: DEFAULT_ZOOM_MOTION_BLUR,
	zoomMotionBlurTuning: DEFAULT_ZOOM_MOTION_BLUR_TUNING,
	classicMode: false,
	cursorFollow: true,
	keyframesDriven: false,
	spring: DEFAULT_CAMERA_SPRING,
	regions: [],
};

export const DEFAULT_CURSOR: CursorSettings = {
	enabled: true,
	loop: false,
	style: DEFAULT_CURSOR_STYLE,
	size: DEFAULT_CURSOR_SIZE,
	smoothing: DEFAULT_CURSOR_SMOOTHING,
	motionBlur: DEFAULT_CURSOR_MOTION_BLUR,
	clickBounce: DEFAULT_CURSOR_CLICK_BOUNCE,
	clickBounceDuration: DEFAULT_CURSOR_CLICK_BOUNCE_DURATION,
	clickEffect: DEFAULT_CURSOR_CLICK_EFFECT,
	clickEffectColor: DEFAULT_CURSOR_CLICK_EFFECT_COLOR,
	clickEffectScale: DEFAULT_CURSOR_CLICK_EFFECT_SCALE,
	clickEffectOpacity: DEFAULT_CURSOR_CLICK_EFFECT_OPACITY,
	clickEffectDurationMs: DEFAULT_CURSOR_CLICK_EFFECT_DURATION_MS,
	sway: DEFAULT_CURSOR_SWAY,
	spring: DEFAULT_CURSOR_SPRING,
	customAssetRef: null,
	telemetry: [],
};
