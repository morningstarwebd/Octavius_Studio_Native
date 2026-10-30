/**
 * Webcam crop maths: mirror-aware mapping plus the preview view geometry.
 *
 * The stored `webcam.cropRegion` is always in source coordinates, top-left
 * anchored, independent of the mirror flag. The editor shows the source the way
 * the overlay does (mirrored when `webcam.mirror` is on), so a drag on the
 * visual left edge must move the source-space right edge. `mirrorCropRegion` is
 * that involution; applying it before and after a drag keeps the stored crop
 * authoritative while the dialog stays WYSIWYG.
 */

import type { CropRegion } from "./types";
import { normalizeWebcamCropRegion } from "./webcam";

/** Flip a crop horizontally: `x' = 1 - x - width`. Its own inverse. */
export function mirrorCropRegion(
	cropRegion?: Partial<CropRegion> | null,
): CropRegion {
	const crop = normalizeWebcamCropRegion(cropRegion);
	const x = Math.min(1 - crop.width, Math.max(0, 1 - crop.x - crop.width));
	return { x, y: crop.y, width: crop.width, height: crop.height };
}

/** Stored crop → the rect the dialog and overlay draw. */
export function toDisplayCrop(
	cropRegion: Partial<CropRegion> | null | undefined,
	mirror: boolean,
): CropRegion {
	const crop = normalizeWebcamCropRegion(cropRegion);
	return mirror ? mirrorCropRegion(crop) : crop;
}

/** The dialog's rect → the stored crop. `toDisplayCrop`s inverse. */
export function fromDisplayCrop(
	cropRegion: Partial<CropRegion> | null | undefined,
	mirror: boolean,
): CropRegion {
	const crop = normalizeWebcamCropRegion(cropRegion);
	return mirror ? mirrorCropRegion(crop) : crop;
}

export interface WebcamCropView {
	/** Size and offset of the media element inside the clipped display box. */
	width: number;
	height: number;
	left: number;
	top: number;
}

/**
 * How to place the full source inside a `boxWidth × boxHeight` window so only
 * `crop` is visible: size the media up by the reciprocal of the crop span and
 * shift it by the crop origin. With a default crop this is the identity box.
 */
export function webcamCropView(
	cropRegion: Partial<CropRegion> | null | undefined,
	boxWidth: number,
	boxHeight: number,
): WebcamCropView {
	const crop = normalizeWebcamCropRegion(cropRegion);
	const width = Math.max(1, boxWidth) / crop.width;
	const height = Math.max(1, boxHeight) / crop.height;
	return {
		width,
		height,
		// `0 - x` keeps a zero origin positive (no `-0`), so identity views
		// compare equal to `{ left: 0, top: 0 }`.
		left: 0 - crop.x * width,
		top: 0 - crop.y * height,
	};
}
