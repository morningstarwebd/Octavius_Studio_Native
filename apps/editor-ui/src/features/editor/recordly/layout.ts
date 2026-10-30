/**
 * Presentation geometry: padding, crop, border radius and canvas sizing.
 *
 * These functions are renderer-neutral and shared by the preview overlay, the
 * region editor and the Rust camera geometry. They intentionally mirror the
 * documented behaviour: padding is a percentage scaled by 0.2, crop is a
 * normalised source rect, and the mask is the cropped video rect.
 */

import {
	ADVANCED_VERTICAL_PADDING_MAX,
	BASE_PREVIEW_HEIGHT,
	BASE_PREVIEW_WIDTH,
	PADDING_SCALE_FACTOR,
} from "./defaults";
import type {
	AppearanceSettings,
	AspectRatio,
	CropRegion,
	Padding,
} from "./types";

export {
	ADVANCED_VERTICAL_PADDING_MAX,
	BASE_PREVIEW_HEIGHT,
	BASE_PREVIEW_WIDTH,
	PADDING_SCALE_FACTOR,
};

export interface FrameInsets {
	top: number;
	right: number;
	bottom: number;
	left: number;
}

export interface PaddedLayout {
	scale: number;
	centerOffsetX: number;
	centerOffsetY: number;
	spriteX: number;
	spriteY: number;
	fullFrameDisplayW: number;
	fullFrameDisplayH: number;
	fullVideoDisplayWidth: number;
	fullVideoDisplayHeight: number;
	croppedDisplayWidth: number;
	croppedDisplayHeight: number;
	cropStartX: number;
	cropStartY: number;
}

export function scalePreviewBorderRadius(
	width: number,
	height: number,
	borderRadiusPercent = 0,
): number {
	if (width <= 0 || height <= 0) return 0;
	return (
		(Math.min(width, height) * Math.min(50, Math.max(0, borderRadiusPercent))) /
		100
	);
}

export function isZeroPadding(padding: Padding | number): boolean {
	if (typeof padding === "number") return padding === 0;
	return (
		padding.top === 0 &&
		padding.bottom === 0 &&
		padding.left === 0 &&
		padding.right === 0
	);
}

export function computePaddedLayout(params: {
	width: number;
	height: number;
	padding: Padding | number;
	frameInsets?: FrameInsets | null;
	cropRegion: CropRegion;
	videoWidth: number;
	videoHeight: number;
}): PaddedLayout {
	const {
		width,
		height,
		padding,
		frameInsets,
		cropRegion,
		videoWidth,
		videoHeight,
	} = params;
	const p =
		typeof padding === "number"
			? { top: padding, bottom: padding, left: padding, right: padding }
			: padding;

	const isAdvancedPadding =
		typeof padding !== "number" && padding.linked === false;
	const clampPercent = (value: number, max = 100) =>
		Math.min(max, Math.max(0, value));
	const leftPercent = clampPercent(p.left);
	const rightPercent = clampPercent(p.right);
	const topPercent = clampPercent(
		p.top,
		isAdvancedPadding ? ADVANCED_VERTICAL_PADDING_MAX : 100,
	);
	const bottomPercent = clampPercent(
		p.bottom,
		isAdvancedPadding ? ADVANCED_VERTICAL_PADDING_MAX : 100,
	);
	const leftPadFrac = (leftPercent / 100) * PADDING_SCALE_FACTOR;
	const rightPadFrac = (rightPercent / 100) * PADDING_SCALE_FACTOR;
	const topPadFrac = (Math.min(topPercent, 100) / 100) * PADDING_SCALE_FACTOR;
	const bottomPadFrac =
		(Math.min(bottomPercent, 100) / 100) * PADDING_SCALE_FACTOR;

	const availableFracW = Math.max(0, 1 - leftPadFrac - rightPadFrac);
	const availableFracH = Math.max(0, 1 - topPadFrac - bottomPadFrac);
	const maxDisplayWidth = width * availableFracW;
	const maxDisplayHeight = height * availableFracH;

	const crop = cropRegion;
	const croppedVideoWidth = videoWidth * crop.width;
	const croppedVideoHeight = videoHeight * crop.height;

	const insets = frameInsets;
	const screenFracW = insets ? 1 - insets.left - insets.right : 1;
	const screenFracH = insets ? 1 - insets.top - insets.bottom : 1;

	const fullFrameVideoW = croppedVideoWidth / screenFracW;
	const fullFrameVideoH = croppedVideoHeight / screenFracH;

	const scale = Math.min(
		fullFrameVideoW > 0 ? maxDisplayWidth / fullFrameVideoW : 0,
		fullFrameVideoH > 0 ? maxDisplayHeight / fullFrameVideoH : 0,
	);

	const fullVideoDisplayWidth = videoWidth * scale;
	const fullVideoDisplayHeight = videoHeight * scale;
	const croppedDisplayWidth = croppedVideoWidth * scale;
	const croppedDisplayHeight = croppedVideoHeight * scale;
	const fullFrameDisplayW = fullFrameVideoW * scale;
	const fullFrameDisplayH = fullFrameVideoH * scale;

	const availableCenterX = leftPadFrac * width + maxDisplayWidth / 2;
	const availableCenterY = isAdvancedPadding
		? (() => {
				const verticalTravel = Math.max(0, height - fullFrameDisplayH);
				const centeredOffsetY = verticalTravel / 2;
				const directionalOffsetY =
					centeredOffsetY +
					((topPercent - bottomPercent) / ADVANCED_VERTICAL_PADDING_MAX) *
						centeredOffsetY;
				const frameOffsetY = Math.min(
					verticalTravel,
					Math.max(0, directionalOffsetY),
				);
				return frameOffsetY + fullFrameDisplayH / 2;
			})()
		: topPadFrac * height + maxDisplayHeight / 2;

	const frameCenterX = availableCenterX - fullFrameDisplayW / 2;
	const frameCenterY = availableCenterY - fullFrameDisplayH / 2;
	const centerOffsetX = insets
		? frameCenterX + insets.left * fullFrameDisplayW
		: frameCenterX;
	const centerOffsetY = insets
		? frameCenterY + insets.top * fullFrameDisplayH
		: frameCenterY;

	return {
		scale,
		centerOffsetX,
		centerOffsetY,
		spriteX: centerOffsetX - crop.x * fullVideoDisplayWidth,
		spriteY: centerOffsetY - crop.y * fullVideoDisplayHeight,
		fullFrameDisplayW,
		fullFrameDisplayH,
		fullVideoDisplayWidth,
		fullVideoDisplayHeight,
		croppedDisplayWidth,
		croppedDisplayHeight,
		cropStartX: crop.x * videoWidth,
		cropStartY: crop.y * videoHeight,
	};
}

export interface MaskRect {
	x: number;
	y: number;
	width: number;
	height: number;
	radius: number;
}

export function computeMaskRect(
	layout: PaddedLayout,
	borderRadiusPercent: number,
): MaskRect {
	return {
		x: layout.centerOffsetX,
		y: layout.centerOffsetY,
		width: layout.croppedDisplayWidth,
		height: layout.croppedDisplayHeight,
		radius: scalePreviewBorderRadius(
			layout.croppedDisplayWidth,
			layout.croppedDisplayHeight,
			borderRadiusPercent,
		),
	};
}

export function parseAspectRatio(
	value: AspectRatio,
): { width: number; height: number } | null {
	if (value === "native") return null;
	const match = /^(\d+(?:\.\d+)?):(\d+(?:\.\d+)?)$/.exec(value);
	if (!match) return null;
	const width = Number(match[1]);
	const height = Number(match[2]);
	if (
		!Number.isFinite(width) ||
		!Number.isFinite(height) ||
		width <= 0 ||
		height <= 0
	) {
		return null;
	}
	return { width, height };
}

/**
 * Resolve the project canvas for an aspect preset, keeping the native short
 * side as the reference so changing aspect never silently upscales footage.
 */
export function resolveCanvasSize(
	aspect: AspectRatio,
	nativeWidth: number,
	nativeHeight: number,
): { width: number; height: number } {
	const safeWidth = Math.max(2, Math.round(nativeWidth) || BASE_PREVIEW_WIDTH);
	const safeHeight = Math.max(
		2,
		Math.round(nativeHeight) || BASE_PREVIEW_HEIGHT,
	);
	const ratio = parseAspectRatio(aspect);
	if (!ratio) {
		return { width: even(safeWidth), height: even(safeHeight) };
	}

	const target = ratio.width / ratio.height;
	const native = safeWidth / safeHeight;
	if (Math.abs(target - native) < 1e-6) {
		return { width: even(safeWidth), height: even(safeHeight) };
	}
	if (target > native) {
		return { width: even(safeWidth), height: even(safeWidth / target) };
	}
	return { width: even(safeHeight * target), height: even(safeHeight) };
}

function even(value: number): number {
	const rounded = Math.max(2, Math.round(value));
	return rounded % 2 === 0 ? rounded : rounded + 1;
}

export function normalizeCropRegion(
	crop?: Partial<CropRegion> | null,
): CropRegion {
	const x = clamp01(crop?.x ?? 0, 0.99);
	const y = clamp01(crop?.y ?? 0, 0.99);
	const width = clamp01(crop?.width ?? 1, 1 - x, 0.01);
	const height = clamp01(crop?.height ?? 1, 1 - y, 0.01);
	return { x, y, width, height };
}

function clamp01(value: number, max: number, min = 0): number {
	if (!Number.isFinite(value)) return min;
	return Math.min(max, Math.max(min, value));
}

export function isDefaultCrop(
	crop: Partial<CropRegion> | null | undefined,
): boolean {
	const normalized = normalizeCropRegion(crop);
	return (
		normalized.x <= 0 &&
		normalized.y <= 0 &&
		normalized.width >= 1 &&
		normalized.height >= 1
	);
}

/** Camera geometry for the current appearance and canvas. */
export function resolveCameraGeometry(
	appearance: AppearanceSettings,
	stageWidth: number,
	stageHeight: number,
	videoWidth: number,
	videoHeight: number,
): {
	stageWidth: number;
	stageHeight: number;
	maskX: number;
	maskY: number;
	maskWidth: number;
	maskHeight: number;
} {
	const layout = computePaddedLayout({
		width: stageWidth,
		height: stageHeight,
		padding: appearance.padding,
		cropRegion: appearance.cropRegion,
		videoWidth,
		videoHeight,
	});
	// `centerOffset*` is already the frame's top-left corner (the layout centres
	// by subtracting half the frame from the available centre), which is the
	// mask origin every consumer assumes: the camera reads
	// `maskX + focus.cx * maskWidth`, the cursor overlay reads
	// `maskX + cx * maskWidth`, and `computeRecordingFrame` places the frame box
	// at `maskX`. Subtracting half the mask again put the frame and the pointer
	// half a frame off.
	return {
		stageWidth,
		stageHeight,
		maskX: layout.centerOffsetX,
		maskY: layout.centerOffsetY,
		maskWidth: layout.croppedDisplayWidth,
		maskHeight: layout.croppedDisplayHeight,
	};
}
