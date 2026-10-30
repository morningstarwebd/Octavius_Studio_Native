/**
 * Webcam overlay geometry.
 *
 * Clean-room port of the reference webcam-overlay maths: reference-viewport
 * scaling, roundness, position presets, crop normalisation and source-rect
 * projection. All functions are pure and resolution independent so the native
 * renderer can mirror them exactly.
 */

import {
	MIN_WEBCAM_OVERLAY_SIZE_PX,
	WEBCAM_REFERENCE_VIEWPORT_HEIGHT,
	WEBCAM_REFERENCE_VIEWPORT_WIDTH,
} from "./defaults";
import type {
	CropRegion,
	WebcamCorner,
	WebcamOverlaySettings,
	WebcamPositionPreset,
} from "./types";

export { MIN_WEBCAM_OVERLAY_SIZE_PX, WEBCAM_REFERENCE_VIEWPORT_WIDTH };

function clamp(value: number, min: number, max: number): number {
	return Math.min(max, Math.max(min, value));
}

function finiteOr(value: unknown, fallback: number): number {
	return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

/** Convert a reference-viewport pixel value to the current container width. */
export function scaleWebcamOverlayPixels(
	value: number,
	containerWidth: number,
): number {
	const safeValue = Math.max(0, finiteOr(value, 0));
	const safeWidth = Math.max(0, finiteOr(containerWidth, 0));
	return safeValue * (safeWidth / WEBCAM_REFERENCE_VIEWPORT_WIDTH);
}

/**
 * Roundness is expressed as a percentage and eased with a square root so the
 * visual change feels linear to the user while the geometry stays circular.
 */
export function getWebcamCornerRadiusPx(
	roundnessPercent: number,
	width: number,
	height: number,
): number {
	const safeRoundness = clamp(finiteOr(roundnessPercent, 0), 0, 100);
	const strengthened = Math.sqrt(safeRoundness / 100);
	return (Math.max(0, Math.min(width, height)) / 2) * strengthened;
}

/**
 * Legacy projects stored a corner radius in pixels. Recover the equivalent
 * roundness percentage so old documents keep their appearance.
 */
export function convertLegacyWebcamRadiusToRoundness(
	radiusPixels: number,
	widthPercent: number,
	heightPercent: number,
): number {
	const referenceShortSide =
		WEBCAM_REFERENCE_VIEWPORT_HEIGHT *
		(clamp(Math.min(widthPercent, heightPercent), 10, 100) / 100);
	const normalized = clamp(
		Math.max(0, finiteOr(radiusPixels, 0)) / (referenceShortSide / 2),
		0,
		1,
	);
	return normalized ** 2 * 100;
}

const WEBCAM_PRESET_POINTS: Record<
	WebcamPositionPreset,
	{ x: number; y: number }
> = {
	"top-left": { x: 0, y: 0 },
	"top-center": { x: 0.5, y: 0 },
	"top-right": { x: 1, y: 0 },
	"center-left": { x: 0, y: 0.5 },
	center: { x: 0.5, y: 0.5 },
	"center-right": { x: 1, y: 0.5 },
	"bottom-left": { x: 0, y: 1 },
	"bottom-center": { x: 0.5, y: 1 },
	"bottom-right": { x: 1, y: 1 },
	custom: { x: 1, y: 1 },
};

export function getWebcamPositionForPreset(preset: WebcamPositionPreset): {
	x: number;
	y: number;
} {
	return { ...WEBCAM_PRESET_POINTS[preset] };
}

function isCornerPreset(preset: WebcamPositionPreset): preset is WebcamCorner {
	return (
		preset === "top-left" ||
		preset === "top-right" ||
		preset === "bottom-left" ||
		preset === "bottom-right"
	);
}

/** Corner presets win; every other preset keeps the stored legacy corner. */
export function resolveWebcamCorner(
	preset: WebcamPositionPreset,
	legacyCorner: WebcamCorner,
): WebcamCorner {
	return isCornerPreset(preset) ? preset : legacyCorner;
}

/** Webcam shrinks with the camera so it does not grow when the scene zooms. */
export function getWebcamOverlayScale(
	zoomScale: number,
	reactToZoom: boolean,
): number {
	const safeZoom = finiteOr(zoomScale, 1) > 0 ? finiteOr(zoomScale, 1) : 1;
	return reactToZoom ? 1 / safeZoom : 1;
}

export function getWebcamOverlaySizePx(input: {
	containerWidth: number;
	containerHeight: number;
	sizePercent: number;
	margin: number;
	zoomScale: number;
	reactToZoom: boolean;
}): number {
	const {
		containerWidth,
		containerHeight,
		sizePercent,
		margin,
		zoomScale,
		reactToZoom,
	} = input;
	const minDimension = Math.min(containerWidth, containerHeight);
	const clampedPercent = clamp(finiteOr(sizePercent, 40), 10, 100);
	const safeMargin = Math.max(0, finiteOr(margin, 0));
	const maxSize = Math.max(
		MIN_WEBCAM_OVERLAY_SIZE_PX,
		minDimension - safeMargin * 2,
	);
	const scaled =
		minDimension *
		(clampedPercent / 100) *
		getWebcamOverlayScale(zoomScale, reactToZoom);
	return Math.min(maxSize, Math.max(MIN_WEBCAM_OVERLAY_SIZE_PX, scaled));
}

export function getWebcamOverlayDimensionsPx(input: {
	containerWidth: number;
	containerHeight: number;
	widthPercent: number;
	heightPercent: number;
	margin: number;
	zoomScale: number;
	reactToZoom: boolean;
}): { width: number; height: number } {
	return {
		width: getWebcamOverlaySizePx({
			...input,
			sizePercent: input.widthPercent,
		}),
		height: getWebcamOverlaySizePx({
			...input,
			sizePercent: input.heightPercent,
		}),
	};
}

export function getWebcamOverlayPosition(input: {
	containerWidth: number;
	containerHeight: number;
	size?: number;
	width?: number;
	height?: number;
	margin: number;
	positionPreset: WebcamPositionPreset;
	positionX: number;
	positionY: number;
	legacyCorner: WebcamCorner;
}): { x: number; y: number } {
	const safeMargin = Math.max(0, finiteOr(input.margin, 0));
	const overlayWidth = Math.max(0, input.width ?? input.size ?? 0);
	const overlayHeight = Math.max(0, input.height ?? input.size ?? overlayWidth);
	const availableWidth = Math.max(
		0,
		input.containerWidth - overlayWidth - safeMargin * 2,
	);
	const availableHeight = Math.max(
		0,
		input.containerHeight - overlayHeight - safeMargin * 2,
	);
	const presetPosition =
		input.positionPreset === "custom"
			? {
					x: clamp(finiteOr(input.positionX, 1), 0, 1),
					y: clamp(finiteOr(input.positionY, 1), 0, 1),
				}
			: getWebcamPositionForPreset(input.positionPreset || input.legacyCorner);

	return {
		x: safeMargin + availableWidth * presetPosition.x,
		y: safeMargin + availableHeight * presetPosition.y,
	};
}

export function normalizeWebcamCropRegion(
	cropRegion?: Partial<CropRegion> | null,
): CropRegion {
	const candidate = cropRegion ?? {};
	const x = clamp(finiteOr(candidate.x, 0), 0, 0.99);
	const y = clamp(finiteOr(candidate.y, 0), 0, 0.99);
	const width = clamp(finiteOr(candidate.width, 1), 0.01, 1 - x);
	const height = clamp(finiteOr(candidate.height, 1), 0.01, 1 - y);
	return { x, y, width, height };
}

export function isWebcamCropRegionDefault(
	cropRegion?: Partial<CropRegion> | null,
): boolean {
	const crop = normalizeWebcamCropRegion(cropRegion);
	return crop.x <= 0 && crop.y <= 0 && crop.width >= 1 && crop.height >= 1;
}

/** Project the normalised crop into pixel coordinates of the webcam source. */
export function getWebcamCropSourceRect(
	cropRegion: Partial<CropRegion> | null | undefined,
	sourceWidth: number,
	sourceHeight: number,
): { sx: number; sy: number; sw: number; sh: number } {
	const crop = normalizeWebcamCropRegion(cropRegion);
	const safeWidth = Math.max(1, sourceWidth);
	const safeHeight = Math.max(1, sourceHeight);
	const sx = clamp(crop.x * safeWidth, 0, safeWidth - 1);
	const sy = clamp(crop.y * safeHeight, 0, safeHeight - 1);
	const sw = clamp(crop.width * safeWidth, 1, safeWidth - sx);
	const sh = clamp(crop.height * safeHeight, 1, safeHeight - sy);
	return { sx, sy, sw, sh };
}

/**
 * Keep the webcam aspect ratio intact when the user crops the source. Only
 * applies while width and height are locked together; a deliberate non-square
 * size is always preserved.
 */
export function getCropMatchedWebcamHeightPercent(
	widthPercent: number,
	heightPercent: number,
	sourceWidth: number | null | undefined,
	sourceHeight: number | null | undefined,
	cropRegion: Partial<CropRegion> | null | undefined,
): number {
	const safeWidthPercent = finiteOr(widthPercent, 40);
	const safeHeightPercent = finiteOr(heightPercent, safeWidthPercent);
	if (Math.abs(safeWidthPercent - safeHeightPercent) > 0.001) {
		return clamp(safeHeightPercent, 10, 100);
	}
	if (isWebcamCropRegionDefault(cropRegion)) {
		return clamp(safeHeightPercent, 10, 100);
	}

	const crop = normalizeWebcamCropRegion(cropRegion);
	const sourceAspect =
		typeof sourceWidth === "number" &&
		typeof sourceHeight === "number" &&
		Number.isFinite(sourceWidth) &&
		Number.isFinite(sourceHeight) &&
		sourceWidth > 0 &&
		sourceHeight > 0
			? sourceWidth / sourceHeight
			: 1;
	const cropAspect = (crop.width * sourceAspect) / Math.max(0.001, crop.height);
	if (!Number.isFinite(cropAspect) || cropAspect <= 0) {
		return clamp(safeHeightPercent, 10, 100);
	}
	return clamp(safeWidthPercent / cropAspect, 10, 100);
}

/** Is the webcam visible at this timeline position (ignoring enabled/source)? */
export function isWebcamVisibleAt(
	webcam: WebcamOverlaySettings,
	timeMs: number,
): boolean {
	const ranges = webcam.visibleRanges;
	if (!ranges || ranges.length === 0) return true;
	return ranges.some(
		(range) => timeMs >= range.startMs && timeMs <= range.endMs,
	);
}

export interface WebcamLayout {
	visible: boolean;
	x: number;
	y: number;
	width: number;
	height: number;
	cornerRadius: number;
	scale: number;
}

/**
 * Resolve the full webcam overlay layout for a container and camera scale.
 * `zoomScale` is the evaluated camera scale at the current frame.
 */
export function resolveWebcamLayout(input: {
	webcam: WebcamOverlaySettings;
	containerWidth: number;
	containerHeight: number;
	zoomScale: number;
	timeMs: number;
	sourceWidth?: number | null;
	sourceHeight?: number | null;
}): WebcamLayout | null {
	const { webcam, containerWidth, containerHeight, zoomScale, timeMs } = input;
	if (!webcam.enabled || !webcam.sourcePath) return null;
	if (!isWebcamVisibleAt(webcam, timeMs)) return null;

	const heightPercent = getCropMatchedWebcamHeightPercent(
		webcam.width,
		webcam.height,
		input.sourceWidth,
		input.sourceHeight,
		webcam.cropRegion,
	);
	const { width, height } = getWebcamOverlayDimensionsPx({
		containerWidth,
		containerHeight,
		widthPercent: webcam.width,
		heightPercent,
		margin: webcam.margin,
		zoomScale,
		reactToZoom: webcam.reactToZoom,
	});
	const position = getWebcamOverlayPosition({
		containerWidth,
		containerHeight,
		width,
		height,
		margin: webcam.margin,
		positionPreset: webcam.positionPreset,
		positionX: webcam.positionX,
		positionY: webcam.positionY,
		legacyCorner: webcam.corner,
	});

	return {
		visible: true,
		x: position.x,
		y: position.y,
		width,
		height,
		cornerRadius:
			webcam.cornerRadius != null
				? Math.min(webcam.cornerRadius, Math.min(width, height) / 2)
				: getWebcamCornerRadiusPx(webcam.roundness, width, height),
		scale: getWebcamOverlayScale(zoomScale, webcam.reactToZoom),
	};
}
