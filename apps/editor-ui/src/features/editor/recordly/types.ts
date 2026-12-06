/**
 * Screen-recording domain types.
 *
 * Everything here is serializable and lives under `clip.details.recordly`.
 * Octavius remains the owner of the project, timeline, playhead and export.
 */

export type ZoomDepth = 1 | 2 | 3 | 4 | 5 | 6;
export type ZoomMode = "auto" | "manual";
export type ZoomTransitionEasing =
	| "recordly"
	| "glide"
	| "smooth"
	| "snappy"
	| "linear";

export interface ZoomFocus {
	/** Normalised horizontal centre, 0..1. */
	cx: number;
	/** Normalised vertical centre, 0..1. */
	cy: number;
}

export interface ZoomRegion {
	id: string;
	startMs: number;
	endMs: number;
	depth: ZoomDepth;
	focus: ZoomFocus;
	mode?: ZoomMode;
}

export type CursorInteractionType =
	| "move"
	| "click"
	| "double-click"
	| "right-click"
	| "middle-click"
	| "mouseup";

export type CursorType =
	| "arrow"
	| "text"
	| "pointer"
	| "crosshair"
	| "open-hand"
	| "closed-hand"
	| "resize-ew"
	| "resize-ns"
	| "not-allowed";

export interface CursorTelemetryPoint {
	timeMs: number;
	cx: number;
	cy: number;
	pressure?: number;
	interactionType?: CursorInteractionType;
	cursorType?: CursorType;
}

export type CursorStyle =
	| "macos"
	| "tahoe"
	| "tahoe-inverted"
	| "windows11"
	| "dot"
	| "figma"
	| (string & {});

export type CursorClickEffectStyle = "none" | "spotlight" | "ripple" | "echo";

export interface CursorSpringTuning {
	stiffnessMultiplier: number;
	dampingMultiplier: number;
	massMultiplier: number;
}

export interface ZoomMotionBlurTuning {
	panVelocityThreshold: number;
	zoomVelocityThreshold: number;
	maxDirectionalBlurPx: number;
	maxRadialBlurStrength: number;
	panResponsePerSecond: number;
	zoomResponsePerSecond: number;
	zoomSafeZoneRadiusPx: number;
}

export interface CursorSettings {
	enabled: boolean;
	loop: boolean;
	style: CursorStyle;
	size: number;
	smoothing: number;
	motionBlur: number;
	clickBounce: number;
	clickBounceDuration: number;
	clickEffect: CursorClickEffectStyle;
	clickEffectColor: string;
	clickEffectScale: number;
	clickEffectOpacity: number;
	clickEffectDurationMs: number;
	sway: number;
	spring: CursorSpringTuning;
	/** Asset reference for a user-supplied cursor image. Never a bundled asset. */
	customAssetRef?: string | null;
	telemetry: CursorTelemetryPoint[];
}

export interface CameraSettings {
	connectZooms: boolean;
	zoomInDurationMs: number;
	zoomInOverlapMs: number;
	zoomOutDurationMs: number;
	connectedZoomGapMs: number;
	connectedZoomDurationMs: number;
	zoomInEasing: ZoomTransitionEasing;
	zoomOutEasing: ZoomTransitionEasing;
	connectedZoomEasing: ZoomTransitionEasing;
	zoomSmoothness: number;
	zoomMotionBlur: number;
	zoomMotionBlurTuning: ZoomMotionBlurTuning;
	classicMode: boolean;
	cursorFollow: boolean;
	/** True when a recording generated transform keyframes at stop. */
	keyframesDriven: boolean;
	spring: CursorSpringTuning;
	regions: ZoomRegion[];
}

export interface Padding {
	top: number;
	bottom: number;
	left: number;
	right: number;
	linked?: boolean;
}

export interface CropRegion {
	x: number;
	y: number;
	width: number;
	height: number;
}

export const ASPECT_RATIOS = [
	"native",
	"16:9",
	"9:16",
	"1:1",
	"4:3",
	"4:5",
	"16:10",
	"10:16",
] as const;

export type PresetAspectRatio = (typeof ASPECT_RATIOS)[number];
export type CustomAspectRatio = `${number}:${number}`;
export type AspectRatio = PresetAspectRatio | CustomAspectRatio;

export interface AppearanceSettings {
	wallpaper: string;
	shadowIntensity: number;
	backgroundBlur: number;
	borderRadius: number;
	padding: Padding;
	cropRegion: CropRegion;
	aspectRatio: AspectRatio;
	removeBackground: boolean;
}

export type AnnotationType = "text" | "image" | "figure" | "blur";

export type ArrowDirection =
	| "up"
	| "down"
	| "left"
	| "right"
	| "up-right"
	| "up-left"
	| "down-right"
	| "down-left";

export interface FigureData {
	arrowDirection: ArrowDirection;
	color: string;
	strokeWidth: number;
}

export interface AnnotationTextStyle {
	color: string;
	backgroundColor: string;
	fontSize: number;
	fontFamily: string;
	fontWeight: "normal" | "bold";
	fontStyle: "normal" | "italic";
	textDecoration: "none" | "underline";
	textAlign: "left" | "center" | "right";
	borderRadius: number;
}

export interface AnnotationRegion {
	id: string;
	startMs: number;
	endMs: number;
	type: AnnotationType;
	content: string;
	textContent?: string;
	imageContent?: string;
	position: { x: number; y: number };
	size: { width: number; height: number };
	style: AnnotationTextStyle;
	zIndex: number;
	trackIndex?: number;
	figureData?: FigureData;
	blurIntensity?: number;
	blurColor?: string;
}

export interface CaptionCueWord {
	text: string;
	startMs: number;
	endMs: number;
	leadingSpace?: boolean;
}

export interface CaptionCue {
	id: string;
	startMs: number;
	endMs: number;
	text: string;
	words?: CaptionCueWord[];
}

export type AutoCaptionAnimation = "none" | "fade" | "rise" | "pop";

export interface AutoCaptionSettings {
	enabled: boolean;
	timelineQuickAdd: boolean;
	language: string;
	fontFamily: string;
	fontSize: number;
	bottomOffset: number;
	maxWidth: number;
	maxRows: number;
	animationStyle: AutoCaptionAnimation;
	boxRadius: number;
	textColor: string;
	inactiveTextColor: string;
	backgroundOpacity: number;
}

export type WebcamCorner =
	| "top-left"
	| "top-right"
	| "bottom-left"
	| "bottom-right";
export type WebcamPositionPreset =
	| WebcamCorner
	| "top-center"
	| "center-left"
	| "center"
	| "center-right"
	| "bottom-center"
	| "custom";

export interface WebcamOverlaySettings {
	visibleRanges?: { startMs: number; endMs: number }[];
	enabled: boolean;
	sourcePath: string | null;
	timeOffsetMs: number;
	mirror: boolean;
	cropRegion: CropRegion;
	corner: WebcamCorner;
	positionPreset: WebcamPositionPreset;
	positionX: number;
	positionY: number;
	size: number;
	width: number;
	height: number;
	reactToZoom: boolean;
	roundness: number;
	cornerRadius?: number;
	shadow: number;
	margin: number;
}

export interface AudioRegion {
	id: string;
	startMs: number;
	endMs: number;
	audioPath: string;
	volume: number;
	normalize?: boolean;
	trackIndex?: number;
}

export type PlaybackSpeed = 0.25 | 0.5 | 0.75 | 1.25 | 1.5 | 1.75 | 2;

export interface SpeedRegion {
	id: string;
	startMs: number;
	endMs: number;
	speed: PlaybackSpeed;
}

export interface TrimRegion {
	id: string;
	startMs: number;
	endMs: number;
}

export interface ClipRegion {
	id: string;
	startMs: number;
	endMs: number;
	sourceStartMs?: number;
	sourceMinMs?: number;
	sourceMaxMs?: number;
	speed: number;
	muted?: boolean;
	showSourceAudio?: boolean;
}

export type CaptureSourceKind = "display" | "window" | "area" | "imported";

/** A span the session clock did not advance, in wall-clock ms from capture start. */
export interface PauseInterval {
	startMs: number;
	endMs: number;
}

export interface CaptureMetadata {
	sourceKind: CaptureSourceKind;
	captureWidth: number;
	captureHeight: number;
	captureFps?: number;
	/** Telemetry coordinates are normalised to the captured frame. */
	coordinateSpace: "captured-frame-normalized";
	captureClockOriginMs?: number;
	/** Paused spans, so media time maps back onto the capture clock. */
	pauseIntervals?: PauseInterval[];
	displayId?: string;
	windowTitle?: string;
}

export interface RecordlyClipData {
	/** Schema version for forward-compatible migration. */
	version: 1;
	enabled: boolean;
	capture?: CaptureMetadata;
	camera: CameraSettings;
	cursor: CursorSettings;
	appearance: AppearanceSettings;
	annotations: AnnotationRegion[];
	/**
	 * Saved caption data only (CP-5): cues/settings persist and can be
	 * exported as .srt/.vtt sidecars, but no production preview/export
	 * path renders them as pixels yet. See `RECORDLY_CAPTION_OVERLAY_RENDERED`.
	 */
	captions: {
		cues: CaptionCue[];
		settings: AutoCaptionSettings;
	};
	webcam: WebcamOverlaySettings;
	audioRegions: AudioRegion[];
	speedRegions: SpeedRegion[];
	clipRegions: ClipRegion[];
}

/** Per-frame camera, cursor and combined results live in `types-frames.ts`. */
export type {
	RecordlyCameraFrame,
	RecordlyCursorFrame,
	RecordlyFrameState,
} from "./types-frames";
