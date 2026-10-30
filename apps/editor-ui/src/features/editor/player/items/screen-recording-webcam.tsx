/**
 * Screen-recording webcam overlay.
 *
 * Places the presenter camera using `resolveWebcamLayout` from the recordly
 * module — all position/size/roundness/zoom-compensation maths lives there.
 * This file only mounts the media element and applies the resolved box, plus the
 * mirror-aware source crop (the overlay shows the same window the crop editor
 * does).
 */

import { memo, useMemo } from "react";
import {
	type WebcamOverlaySettings,
	isWebcamCropRegionDefault,
	normalizeWebcamCropRegion,
	resolveWebcamLayout,
	webcamCropView,
} from "../../recordly";

interface WebcamOverlayProps {
	webcam: WebcamOverlaySettings;
	stageWidth: number;
	stageHeight: number;
	zoomScale: number;
	clipLocalMs: number;
	sourceWidth?: number;
	sourceHeight?: number;
}

export const ScreenRecordingWebcamOverlay = memo(
	function ScreenRecordingWebcamOverlay({
		webcam,
		stageWidth,
		stageHeight,
		zoomScale,
		clipLocalMs,
		sourceWidth,
		sourceHeight,
	}: WebcamOverlayProps) {
		const layout = useMemo(
			() =>
				resolveWebcamLayout({
					webcam,
					containerWidth: stageWidth,
					containerHeight: stageHeight,
					zoomScale,
					timeMs: clipLocalMs,
					sourceWidth,
					sourceHeight,
				}),
			[
				webcam,
				stageWidth,
				stageHeight,
				zoomScale,
				clipLocalMs,
				sourceWidth,
				sourceHeight,
			],
		);
		const crop = useMemo(
			() => normalizeWebcamCropRegion(webcam.cropRegion),
			[webcam.cropRegion],
		);

		if (!layout || !layout.visible || !webcam.sourcePath) return null;

		const radius = Math.max(0, layout.cornerRadius);
		const shadowBlur = Math.max(0, webcam.shadow) * 40;
		const boxShadow =
			shadowBlur > 0
				? `0 ${shadowBlur / 2}px ${shadowBlur}px rgba(0,0,0,0.55)`
				: undefined;
		const mirror = webcam.mirror ? "scaleX(-1)" : undefined;

		if (isWebcamCropRegionDefault(crop)) {
			return (
				<video
					src={webcam.sourcePath}
					muted
					disablePictureInPicture
					playsInline
					style={{
						position: "absolute",
						left: layout.x,
						top: layout.y,
						width: layout.width,
						height: layout.height,
						borderRadius: radius,
						objectFit: "cover",
						transform: mirror,
						boxShadow,
						pointerEvents: "none",
						background: "#000",
					}}
				/>
			);
		}

		// Only the cropped source window is visible: clip a box at the resolved
		// layout and place the full source inside it, scaled up by 1/crop.
		const view = webcamCropView(crop, layout.width, layout.height);
		return (
			<div
				style={{
					position: "absolute",
					left: layout.x,
					top: layout.y,
					width: layout.width,
					height: layout.height,
					borderRadius: radius,
					overflow: "hidden",
					boxShadow,
					pointerEvents: "none",
					background: "#000",
				}}
			>
				<video
					src={webcam.sourcePath}
					muted
					disablePictureInPicture
					playsInline
					style={{
						position: "absolute",
						left: view.left,
						top: view.top,
						width: view.width,
						height: view.height,
						objectFit: "cover",
						transform: mirror,
						background: "#000",
					}}
				/>
			</div>
		);
	},
);
