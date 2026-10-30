"use client";

/**
 * Screen-recording preview layer.
 *
 * The single seam that makes the recordly domain module visible in the live
 * (Remotion) preview. It is mounted inside `BaseSequence`'s container and, in
 * stage space, paints:
 *
 *   1. the background (wallpaper / colour / gradient) with its blur, unless the
 *      recording removes it,
 *   2. the padded, cropped video frame — radius and shadow included — which is
 *      also the clip that the camera zoom must not spill outside of,
 *   3. the camera transform on the footage inside that frame,
 *   4. the replayed cursor, which rides *with* the zoomed footage,
 *   5. the webcam and auto-caption overlays in stage space (the module's
 *      `reactToZoom` compensation already accounts for the camera scale).
 *
 * It renders a transparent fragment (no DOM node) whenever the clip has no
 * recordly data, the feature is disabled, or the native surface is painting the
 * frame — so non-recording clips stay bit-identical and the desktop shell never
 * double-applies (Rust owns those pixels there).
 *
 * All camera/cursor/caption/webcam/frame maths is delegated to the recordly
 * module; this component only wires per-frame values into DOM styles. It never
 * uses React state on the hot path and never rebuilds the 60 Hz camera track per
 * frame — the track is cached in `screen-recording-evaluation.ts`, keyed by a
 * stable identity of the recordly data + geometry.
 */

import React, { useMemo } from "react";
import { AbsoluteFill, useCurrentFrame } from "remotion";
import type { ITrackItem } from "@/features/editor/types";
import { readRecordlyData } from "../../recordly";
import {
	computeRecordingFrame,
	resolveBackgroundBlur,
	resolveFrameShadow,
	resolveWallpaperBackground,
} from "../../recordly/frame";
import {
	evaluateScreenRecordingScene,
	resolveRecordingVideoSize,
} from "../../render/shared/screen-recording-evaluation";
import { useNativeSurfaceOwnsFrame } from "../use-native-surface-owns-frame";
import { ScreenRecordingAnnotationOverlay } from "./screen-recording-annotations";
import { ScreenRecordingCursorOverlay } from "./screen-recording-cursor";
import { ScreenRecordingWebcamOverlay } from "./screen-recording-webcam";
import { ScreenRecordingCaptionOverlay } from "./screen-recording-captions";

export interface ScreenRecordingLayerProps {
	item: ITrackItem;
	fps: number;
	stageWidth: number;
	stageHeight: number;
	children: React.ReactNode;
}

export const ScreenRecordingLayer: React.FC<ScreenRecordingLayerProps> = ({
	item,
	fps,
	stageWidth,
	stageHeight,
	children,
}) => {
	// All hooks run before any conditional return (Rules of Hooks).
	const currentFrame = useCurrentFrame();
	const nativeOwnsFrame = useNativeSurfaceOwnsFrame();
	const recordlyRef = (item.details as Record<string, unknown>)?.recordly;

	// Parse once per data-identity change, never per rendered frame.
	const data = useMemo(
		() =>
			readRecordlyData(recordlyRef as Record<string, unknown> | undefined),
		[recordlyRef],
	);

	const durationMs = Math.max(
		0,
		(item.display?.to ?? 0) - (item.display?.from ?? 0),
	);
	const videoSize = useMemo(
		() =>
			data
				? resolveRecordingVideoSize(
						data,
						item.details as Record<string, unknown>,
					)
				: null,
		[data, item.details],
	);

	const active =
		Boolean(data?.enabled) &&
		!nativeOwnsFrame &&
		data != null &&
		videoSize != null;

	if (!active || !data || !videoSize) return <>{children}</>;

	// Clip-local, display-relative time (matching engine/clip-time.ts).
	// `useCurrentFrame` is already Sequence-local, so it starts at 0 on this clip.
	const clipLocalMs = Math.max(
		0,
		Math.min(durationMs, (currentFrame / (fps || 30)) * 1000),
	);

	// Sample the camera/cursor for this frame. The 60 Hz camera track behind this
	// call is cached by `getScreenRecordingEvaluator` (keyed on recordly data +
	// geometry), so this only reads a value — it never rebuilds the track.
	const { camera, cursor, geometry } = evaluateScreenRecordingScene({
		data,
		clipLocalMs,
		durationMs,
		stageWidth,
		stageHeight,
		videoWidth: videoSize.width,
		videoHeight: videoSize.height,
	});

	const frame = computeRecordingFrame({
		geometry,
		crop: data.appearance.cropRegion,
		stageWidth,
		stageHeight,
		borderRadius: data.appearance.borderRadius,
	});
	const shadow = resolveFrameShadow({
		intensity: data.appearance.shadowIntensity,
		frameWidth: frame.frame.width,
		frameHeight: frame.frame.height,
	});
	const wallpaper = data.appearance.removeBackground
		? null
		: resolveWallpaperBackground(data.appearance.wallpaper);
	const blur = resolveBackgroundBlur(
		data.appearance.backgroundBlur,
		stageWidth,
	);

	const transform = camera.transform;
	const zooming =
		camera.active &&
		(transform.scale !== 1 || transform.x !== 0 || transform.y !== 0);

	return (
		<AbsoluteFill style={{ pointerEvents: "none" }}>
			{wallpaper ? (
				<div
					style={{
						position: "absolute",
						inset: -blur.overscanPx,
						background: wallpaper,
						backgroundSize: "cover",
						backgroundPosition: "center",
						filter: blur.blurPx > 0 ? `blur(${blur.blurPx}px)` : undefined,
					}}
				/>
			) : null}

			<div
				style={{
					position: "absolute",
					left: frame.frame.x,
					top: frame.frame.y,
					width: frame.frame.width,
					height: frame.frame.height,
					borderRadius: frame.frame.radiusPx || undefined,
					boxShadow: shadow ?? undefined,
					overflow: "hidden",
				}}
			>
				{/* Stage-space box, shifted back so the camera transform keeps the
				    coordinates the evaluator produced, then padded/cropped footage. */}
				<div
					style={{
						position: "absolute",
						left: -frame.frame.x,
						top: -frame.frame.y,
						width: stageWidth,
						height: stageHeight,
						transform: zooming
							? `translate(${transform.x}px, ${transform.y}px) scale(${transform.scale})`
							: undefined,
						transformOrigin: "0 0",
						willChange: zooming ? "transform" : undefined,
					}}
				>
					<div
						style={{
							position: "absolute",
							inset: 0,
							transform: frame.isIdentity
								? undefined
								: `translate(${frame.content.translateX}px, ${frame.content.translateY}px) scale(${frame.content.scale})`,
							transformOrigin: "0 0",
						}}
					>
						{children}
					</div>
					{cursor ? (
						<ScreenRecordingCursorOverlay
							cursor={cursor}
							geometry={geometry}
							style={data.cursor.style}
						/>
					) : null}
				</div>
			</div>

			<ScreenRecordingAnnotationOverlay
				annotations={data.annotations}
				stageWidth={stageWidth}
				stageHeight={stageHeight}
				clipLocalMs={clipLocalMs}
			/>
			<ScreenRecordingWebcamOverlay
				webcam={data.webcam}
				stageWidth={stageWidth}
				stageHeight={stageHeight}
				zoomScale={camera.transform.scale}
				clipLocalMs={clipLocalMs}
				sourceWidth={videoSize.width}
				sourceHeight={videoSize.height}
			/>
			<ScreenRecordingCaptionOverlay
				cues={data.captions.cues}
				settings={data.captions.settings}
				stageWidth={stageWidth}
				stageHeight={stageHeight}
				clipLocalMs={clipLocalMs}
			/>
		</AbsoluteFill>
	);
};

export default ScreenRecordingLayer;
