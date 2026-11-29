"use client";

/**
 * Source Control Panel — Octavius Source Monitor (React renderer).
 *
 * All state, media authority, drop handling and donor-adopted edit commands
 * live in `useSourceMonitor`; this file only renders the panel. Adopted from
 * FilmCraft `panels/monitor.rs` / `monitor_view.rs` on 2026-11-28:
 *  - transport: Mark In/Out, Go to In/Out, Clear, Insert (,) / Overwrite (.), Add Marker (M)
 *  - view: zoom ladder, preview resolution, RGBA/waveform/split modes, rulers, guides, safe margins
 * Donor defects deliberately NOT copied: Program-only playback stubs, the
 * sequence-marker misrouting behind "Add Marker", the inert show-transport flag.
 */
import { cn } from "@/lib/utils";
import { Film } from "lucide-react";
import SourceMonitorControls from "./source-monitor-controls";
import SourceMonitorTransport from "./source-monitor-transport";
import SourceMonitorScrubber from "./source-monitor-scrubber";
import SourceGuides from "./source-monitor-guides";
import SourceWaveform from "./source-monitor-waveform";
import { CHANNEL_MATRIX, RGBA_FILTERS } from "./source-monitor-input";
import { useSourceMonitor } from "./source-monitor-controller";

export default function SourceControlPanel() {
	const ctl = useSourceMonitor();

	const picture = ctl.sourceSrc && ctl.sourceType === "video" ? (
		<div className="relative h-full w-full overflow-hidden rounded-lg" style={ctl.pictureStyle}
			onPointerDown={ctl.handlePointerDown} onPointerCancel={ctl.handlePointerCancel} data-automation-id="source.picture">
			<video ref={ctl.setMediaElement} src={ctl.sourceSrc} data-no-panel-toggle
				className={cn("absolute inset-0 h-full w-full cursor-pointer object-contain", ctl.canvasMode && "opacity-0")}
				style={ctl.channelFilter} playsInline muted={ctl.muted}
				onLoadedMetadata={(e) => ctl.handleLoadedMetadata(e.currentTarget)}
				onPlay={() => ctl.setPlaying(true)}
				onPause={(e) => ctl.handlePause(e.currentTarget)}
				onSeeked={(e) => ctl.syncMediaPosition(e.currentTarget)}
				onEnded={(e) => ctl.handleEnded(e.currentTarget)} onClick={ctl.togglePlay} />
			{ctl.canvasMode && <canvas ref={ctl.canvasRef} className="pointer-events-none absolute inset-0 h-full w-full object-contain"
				style={ctl.channelFilter} data-automation-id="source.preview-canvas" />}
			<svg className="pointer-events-none absolute h-0 w-0" aria-hidden="true">
				<defs>{RGBA_FILTERS.map((name) => (
					<filter id={`source-channel-${name}`} key={name} colorInterpolationFilters="sRGB">
						<feColorMatrix type="matrix" values={CHANNEL_MATRIX[name]} />
					</filter>
				))}</defs>
			</svg>
			<SourceGuides widthPx={ctl.videoDimensions?.width ?? 1920} heightPx={ctl.videoDimensions?.height ?? 1080}
				scale={ctl.scale} fps={ctl.sourceFps} showRulers={ctl.showRulers} showGuides={ctl.showGuides}
				guidesLocked={ctl.guidesLocked} safeMargins={ctl.safeMargins}
				guides={ctl.guides} onChangeGuides={ctl.setGuides} />
		</div>
	) : ctl.sourceSrc && ctl.sourceMediaType === "image" ? (
		<div className="flex h-full w-full cursor-grab items-center justify-center" style={ctl.pictureStyle}
			onPointerDown={ctl.handlePointerDown} onPointerCancel={ctl.handlePointerCancel}>
			<img src={ctl.sourceSrc} alt={ctl.sourceName || "Source image"} data-no-panel-toggle className="max-h-full max-w-full object-contain" />
		</div>
	) : null;

	// Audio sources have no picture element, so without this the transport,
	// In/Out, markers and waveform playhead all operate on a null media ref.
	const audioElement = ctl.sourceSrc && ctl.sourceType === "audio" ? (
		<audio ref={ctl.setMediaElement} src={ctl.sourceSrc} preload="metadata" data-no-media-drag data-no-panel-toggle
			onLoadedMetadata={(e) => ctl.handleLoadedMetadata(e.currentTarget)}
			onPlay={() => ctl.setPlaying(true)}
			onPause={(e) => ctl.handlePause(e.currentTarget)}
			onSeeked={(e) => ctl.syncMediaPosition(e.currentTarget)}
			onEnded={(e) => ctl.handleEnded(e.currentTarget)} />
	) : null;

	return (
		<div className="studio-panel flex h-full flex-col overflow-hidden">
			<div className="flex items-center justify-between border-b border-[rgba(255,255,255,0.04)] px-3 py-1.5">
				<span className="text-[11px] font-medium text-foreground/90 normal-case">Source: {ctl.sourceName || "No clip selected"}</span>
			</div>

			<div ref={ctl.stageRef} data-media-drop-zone="source" data-automation-id="source.stage"
				className={cn("relative flex flex-1 flex-col items-center justify-center overflow-auto bg-black/55 px-3 py-3 transition-colors",
					ctl.dragOver && "bg-blue-500/10 ring-2 ring-blue-400/50 ring-inset")}
				onDragOver={ctl.handleDragOver} onDragLeave={ctl.handleDragLeave} onDrop={ctl.handleDrop}>
				{audioElement}
				{ctl.sourceSrc && ctl.showWaveform ? (
					<div className="flex h-full w-full flex-col" data-no-media-drag onPointerDown={ctl.handlePointerDown}>
						{ctl.displayMode !== "audioWaveform" && ctl.sourceType !== "audio" && (
							<div className="relative min-h-0 flex-[0_0_62%]">{picture}</div>
						)}
						<div className={cn("relative min-h-0", ctl.displayMode !== "audioWaveform" && ctl.sourceType !== "audio" ? "flex-1" : "h-full w-full")}>
							<SourceWaveform peaks={ctl.waveformPeaks} loading={ctl.waveformLoading}
								inFraction={ctl.inFrameClamped !== null ? ctl.inFrameClamped / (ctl.totalFrames || 1) : null}
								outFraction={ctl.outFrameClamped !== null ? ctl.outFrameClamped / (ctl.totalFrames || 1) : null}
								playheadFraction={0} getPlayheadFraction={ctl.getWaveformPlayhead}
								onSeekFraction={(fraction) => ctl.goToFrame(Math.floor(fraction * ctl.totalFrames))} />
						</div>
					</div>
				) : picture ?? (
					<div className="flex flex-col items-center gap-2 text-muted-foreground">
						<Film className="h-8 w-8 opacity-25" strokeWidth={1.5} />
						<span className="text-[10px]">Select a media asset to open in Source</span>
					</div>
				)}
			</div>

			<div className="border-t border-[rgba(255,255,255,0.04)] px-3 py-1.5">
				<div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2">
					<span className={cn("studio-timecode justify-self-start text-[10px] tabular-nums", ctl.hasSource ? "text-primary" : "text-muted-foreground/40")}>
						{ctl.hasSource ? ctl.formatTimecode(ctl.inFrameClamped ?? 0, ctl.sourceFps) : "--:--:--:--"}
					</span>
					<span ref={ctl.timecodeRef} className={cn("studio-timecode justify-self-center text-center text-[16px] font-medium tabular-nums", ctl.hasSource ? "text-foreground" : "text-muted-foreground/40")}>
						{ctl.hasSource ? ctl.formatSourceTimecode(0, ctl.sourceFps) : "--:--:--:--"}
					</span>
					<span className={cn("studio-timecode justify-self-end text-[10px] tabular-nums", ctl.hasSource ? "text-primary" : "text-muted-foreground/40")}>
						{ctl.hasSource ? ctl.formatTimecode(ctl.selectedFrames, ctl.sourceFps) : "--:--:--:--"}
					</span>
				</div>
				<div className="mt-1 flex items-center justify-between gap-2">
					<span className="studio-timecode text-[10px] tabular-nums text-muted-foreground">
						{ctl.hasSource ? "00:00:00:00" : "--:--:--:--"}
					</span>
					<SourceMonitorControls zoom={ctl.zoom} onZoomChange={ctl.setZoom}
						resolution={ctl.playbackResolution} onResolutionChange={ctl.setPlaybackResolution}
						pausedResolution={ctl.pausedResolution} onPausedResolutionChange={ctl.setPausedResolution}
						highQualityPlayback={ctl.highQualityPlayback} onHighQualityPlaybackChange={ctl.setHighQualityPlayback}
						displayMode={ctl.displayMode} onDisplayModeChange={ctl.setDisplayMode}
						showRulers={ctl.showRulers} onShowRulersChange={ctl.setShowRulers}
						showGuides={ctl.showGuides} onShowGuidesChange={ctl.setShowGuides}
						guidesLocked={ctl.guidesLocked} onGuidesLockedChange={ctl.setGuidesLocked}
						hasGuides={ctl.guides.length > 0} onClearGuides={() => ctl.setGuides([])}
						safeMargins={ctl.safeMargins} onSafeMarginsChange={ctl.setSafeMargins}
						canShowWaveform={ctl.canShowWaveform} disabled={!ctl.hasSource} />
					<span ref={ctl.frameCounterRef} className="text-[9px] tabular-nums text-muted-foreground">
						{ctl.hasSource ? `Frame 0 / ${ctl.totalFrames}` : "Frame -- / --"}
					</span>
				</div>
				<SourceMonitorScrubber hasSource={ctl.hasSource} totalFrames={ctl.totalFrames} fps={ctl.sourceFps}
					inPct={ctl.inPct} outPct={ctl.outPct} markers={ctl.markers} ticks={ctl.ticks}
					playheadRef={ctl.playheadRef} onSeekFrame={ctl.goToFrame} />
			</div>

			<SourceMonitorTransport hasSource={ctl.hasSource} playing={ctl.playing} muted={ctl.muted}
				showingWaveform={ctl.showWaveform} extracting={ctl.extracting}
				canExtractAudio={ctl.sourceMediaType === "video" || ctl.sourceMediaType === "audio"}
				canExtractVideo={ctl.sourceMediaType === "video"}
				onAddMarker={ctl.addMarker} onSetIn={ctl.setIn} onSetOut={ctl.setOut}
				onGoIn={ctl.goToIn} onStepBack={() => ctl.stepFrame(-1)} onTogglePlay={ctl.togglePlay}
				onStepForward={() => ctl.stepFrame(1)} onGoOut={ctl.goToOut} onClearMarks={ctl.clearInOut}
				onInsert={() => void ctl.insertToTimeline("insert")}
				onOverwrite={() => void ctl.insertToTimeline("overwrite")}
				onExtractAudio={() => void ctl.insertToTimeline("add", "audio")}
				onExtractVideo={() => void ctl.insertToTimeline("add", "video")}
				onToggleMute={ctl.toggleMute} />
		</div>
	);
}
