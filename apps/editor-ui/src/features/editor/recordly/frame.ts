/**
 * Recording frame layout: how appearance settings place the footage inside the
 * stage.
 *
 * Padding shrinks the visible video rect, crop selects a sub-rect of the source,
 * and the camera then zooms inside that rect. This module turns those authored
 * values into one affine map for the content plus the rect that clips it, so
 * preview and export can never disagree about where the footage sits.
 *
 * Pure and React-free on purpose: the numbers are the behaviour contract and are
 * tested without a DOM.
 */

import { scalePreviewBorderRadius } from "./layout";
import { getSceneEffectMetrics } from "./scene-effects";
import type { CropRegion } from "./types";

export interface FrameGeometry {
	maskX: number;
	maskY: number;
	maskWidth: number;
	maskHeight: number;
}

export interface RecordingFrameLayout {
	/** The rect the footage is clipped to, in stage pixels. */
	frame: {
		x: number;
		y: number;
		width: number;
		height: number;
		radiusPx: number;
	};
	/**
	 * Maps the content box (which renders the whole source filling the stage)
	 * onto the frame: the crop sub-rect of the stage box lands exactly on the
	 * frame rect.
	 */
	content: {
		scale: number;
		translateX: number;
		translateY: number;
	};
	/** Identity when nothing is padded or cropped, so ordinary clips never move. */
	isIdentity: boolean;
}

const CROP_MIN = 1e-6;

/** Non-finite authored values must never reach the DOM, so they fall back. */
function finite(value: number, fallback: number): number {
	return Number.isFinite(value) ? value : fallback;
}

function clampCrop(crop: CropRegion): CropRegion {
	const width = Math.min(Math.max(finite(crop.width, 1), CROP_MIN), 1);
	const height = Math.min(Math.max(finite(crop.height, 1), CROP_MIN), 1);
	const x = Math.min(Math.max(finite(crop.x, 0), 0), Math.max(0, 1 - width));
	const y = Math.min(Math.max(finite(crop.y, 0), 0), Math.max(0, 1 - height));
	return { x, y, width, height };
}

/**
 * Resolve the frame rect and the content map for one recording clip.
 *
 * `stageWidth`/`stageHeight` are the composition size; `geometry` is the mask
 * rect the camera already samples against, so the two can never drift apart.
 */
export function computeRecordingFrame(params: {
	geometry: FrameGeometry;
	crop: CropRegion;
	stageWidth: number;
	stageHeight: number;
	borderRadius: number;
}): RecordingFrameLayout {
	const { stageWidth, stageHeight } = params;
	const maskX = finite(params.geometry.maskX, 0);
	const maskY = finite(params.geometry.maskY, 0);
	const frameWidth = Math.max(
		0,
		Math.min(finite(params.geometry.maskWidth, stageWidth), stageWidth),
	);
	const frameHeight = Math.max(
		0,
		Math.min(finite(params.geometry.maskHeight, stageHeight), stageHeight),
	);
	const cropRegion = clampCrop(params.crop);

	if (frameWidth <= 0 || frameHeight <= 0) {
		return {
			frame: {
				x: 0,
				y: 0,
				width: stageWidth,
				height: stageHeight,
				radiusPx: 0,
			},
			content: { scale: 1, translateX: 0, translateY: 0 },
			isIdentity: true,
		};
	}

	// The stage box represents the full source, so the crop sub-rect is
	// `crop.width * stageWidth` wide; scale it up to the frame width.
	const cropBoxWidth = Math.max(1, cropRegion.width * stageWidth);
	const cropBoxHeight = Math.max(1, cropRegion.height * stageHeight);
	const scale = Math.min(
		frameWidth / cropBoxWidth,
		frameHeight / cropBoxHeight,
	);
	// The scaled crop rect is centred inside the frame, and the crop origin of the
	// stage box must land on its left/top edge.
	const translateX =
		maskX +
		(frameWidth - cropBoxWidth * scale) / 2 -
		cropRegion.x * stageWidth * scale;
	const translateY =
		maskY +
		(frameHeight - cropBoxHeight * scale) / 2 -
		cropRegion.y * stageHeight * scale;

	const isIdentity =
		Math.abs(scale - 1) < 1e-9 &&
		Math.abs(translateX) < 1e-9 &&
		Math.abs(translateY) < 1e-9 &&
		Math.abs(frameWidth - stageWidth) < 1e-9 &&
		Math.abs(frameHeight - stageHeight) < 1e-9;

	return {
		frame: {
			x: maskX,
			y: maskY,
			width: frameWidth,
			height: frameHeight,
			radiusPx: scalePreviewBorderRadius(
				frameWidth,
				frameHeight,
				params.borderRadius,
			),
		},
		content: { scale, translateX, translateY },
		isIdentity,
	};
}

/** CSS `background` value for the wallpaper field, or null when it paints nothing. */
export function resolveWallpaperBackground(wallpaper: string): string | null {
	const value = wallpaper.trim();
	if (!value) return null;
	if (/^(linear|radial|conic)-gradient\(/i.test(value)) return value;
	if (/^url\(/i.test(value)) return value;
	if (/^https?:\/\//i.test(value)) return `url("${value}")`;
	if (/^#[0-9a-f]{3,8}$/i.test(value)) return value;
	if (/^(rgb|rgba|hsl|hsla)\(/i.test(value)) return value;
	return null;
}

/**
 * A drop shadow scaled from the frame size.
 *
 * The intensity field is a 0..1 opacity in the authored contract; the offsets are
 * proportional to the frame so the look survives resolution changes. Pinned in
 * `tests/recordly-frame.test.ts` — the reference formula is not numerically
 * documented, so this is the Octavius-side definition.
 */
export function resolveFrameShadow(params: {
	intensity: number;
	frameWidth: number;
	frameHeight: number;
}): string | null {
	const intensity = Math.min(1, Math.max(0, params.intensity));
	if (intensity <= 0) return null;
	const shortSide = Math.min(params.frameWidth, params.frameHeight);
	if (!(shortSide > 0)) return null;
	const blur = Math.round(shortSide * 0.08);
	const offset = Math.round(shortSide * 0.02);
	return `0 ${offset}px ${blur}px rgba(0, 0, 0, ${Math.round(intensity * 100) / 100})`;
}

export interface BackgroundBlurLayout {
	/** CSS blur radius in stage pixels. */
	blurPx: number;
	/** How far the blurred layer must extend past the stage to hide its fade. */
	overscanPx: number;
}

/**
 * Resolve the wallpaper blur for one composition size.
 *
 * `backgroundBlur` is a 0..100 amount authored in 640px-reference pixels, so the
 * same value reads identically at 720p and 4K. `scene-effects.ts` owns that
 * scaling — preview and export go through it rather than inventing a second
 * definition of the unit.
 */
export function resolveBackgroundBlur(
	backgroundBlur: number,
	stageWidth: number,
): BackgroundBlurLayout {
	const metrics = getSceneEffectMetrics({
		viewportWidth: stageWidth,
		backgroundBlur,
		shadowIntensity: 0,
	});
	return {
		blurPx: metrics.backgroundBlurPx,
		overscanPx: metrics.backgroundOverscanPx,
	};
}
