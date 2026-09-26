/**
 * scene/scene.tsx — ENGINE-FIRST
 *
 * Canvas size comes from engine. Clip presence check uses engine selector.
 *
 * Phase 3: the Program Monitor's only pixel surface is
 * `NativePreviewSurface` (Rust playback + renderer + playhead). No Remotion
 * player is mounted — the preview UI chrome (zoom, grid, guides, drawing
 * overlay, interactions, transport) is unchanged around the surface.
 */

import {
	forwardRef,
	useCallback,
	useImperativeHandle,
	useRef,
	useState,
} from "react";
import { useEngineSelector } from "../engine/engine-provider";
import { selectCanvasSize, selectClipCount } from "../engine/selectors";
import useZoom from "../hooks/use-zoom";
import { PreviewDrawingOverlay } from "../player/preview-drawing-overlay";
import Board from "./board";
import SceneEmpty from "./empty";
import GuideLayer from "./guides/GuideLayer";
import { SceneInteractions } from "./interactions";
import MonitorGrid, {
	nextGridMode,
	type MonitorGridMode,
} from "./monitor-grid";
import NativePreviewSurface from "./native-preview-surface";
import PreviewTransport from "./preview-transport";
import { SceneRef } from "./scene.types";

const Scene = forwardRef<SceneRef>((props, ref) => {
	const videoAreaRef = useRef<HTMLDivElement>(null);
	const playerContainerRef = useRef<HTMLDivElement>(null);

	// Monitor reference grid — cycled from the transport row
	// (none → thirds → center → grid)
	const [gridMode, setGridMode] = useState<MonitorGridMode>("none");
	const cycleGrid = useCallback(() => setGridMode((m) => nextGridMode(m)), []);

	// All project dimensions from engine
	const canvasSize = useEngineSelector(selectCanvasSize);
	const engineClipCount = useEngineSelector(selectClipCount);

	// Fit is measured against the VIDEO AREA only — the transport strip below
	// is a fixed-height control zone and must not overlap the fitted video.
	const { zoom, handlePinch, recalculateZoom } = useZoom(
		videoAreaRef as React.RefObject<HTMLDivElement>,
		canvasSize,
	);

	useImperativeHandle(ref, () => ({ recalculateZoom }));

	const hasClips = engineClipCount > 0;

	return (
		<div
			style={{
				width: "100%",
				height: "100%",
				position: "relative",
				flex: 1,
				overflow: "hidden",
				background: "transparent",
				display: "flex",
				flexDirection: "column",
			}}
		>
			{/* Video stage — controlled breathing room around the canvas (spec §4-5) */}
			<div
				ref={videoAreaRef}
				style={{
					position: "relative",
					flex: 1,
					minHeight: 0,
					overflow: "hidden",
					display: "flex",
					justifyContent: "center",
					alignItems: "center",
				}}
			>
				{/* Monitor reference grid — BEHIND the canvas (DOM order paints the
				    player container above it); belongs to the stage, not the
				    footage (spec §5). Cycled from the transport row. */}
				<MonitorGrid mode={gridMode} />
				{!hasClips && <SceneEmpty />}
				<div
					style={{
						width: canvasSize.width,
						height: canvasSize.height,
						background: "#000000",
						transform: `scale(${zoom})`,
						transformOrigin: "center center",
						position: "relative",
						flexShrink: 0,
					}}
					ref={playerContainerRef}
					className="player-container bg-sidebar"
				>
					<div
						style={{
							position: "absolute",
							zIndex: 100,
							pointerEvents: "none",
							width: canvasSize.width,
							height: canvasSize.height,
							background: "transparent",
							boxShadow:
								"0 0 0 5000px #0E0E12, 0 0 0 1px rgba(255,255,255,0.045)",
						}}
					/>
					<Board size={canvasSize}>
						<NativePreviewSurface
							canvasWidth={canvasSize.width}
							canvasHeight={canvasSize.height}
							zoom={zoom}
						/>
						<PreviewDrawingOverlay
							containerRef={
								playerContainerRef as React.RefObject<HTMLDivElement>
							}
						/>
						<SceneInteractions
							containerRef={videoAreaRef as React.RefObject<HTMLDivElement>}
							playerContainerRef={
								playerContainerRef as React.RefObject<HTMLDivElement>
							}
							zoom={zoom}
							size={canvasSize}
						/>
					</Board>
					{/* Composition guide overlays — project-resolution SVG, zoom-inherited, UI-only */}
					<GuideLayer />
				</div>
			</div>
			{/* Integrated monitor controls (spec §6-22) — compact strip, not a panel */}
			<PreviewTransport gridMode={gridMode} onCycleGrid={cycleGrid} />
		</div>
	);
});

Scene.displayName = "Scene";
export default Scene;
