"use client";

/**
 * SourceMonitor.tsx — the Source Monitor panel (plan Phase 1).
 *
 * Independent source-media review surface: own Rust decode session and
 * clock (`octavius_source_*`), own canvas binding slot ("source"), never
 * touching Program transport/playhead. Layout follows the dual-monitor
 * reference: header, viewport, timecode readouts, ruler, transport,
 * Insert/Overwrite row. Phase-gated controls (markers, Insert/Overwrite,
 * drag handles, playback resolution) render disabled with their phase
 * named — nothing here is a fake control.
 */

import React, { useEffect, useRef, useState } from "react";
import { Film, Music } from "lucide-react";
import WebGPUPreviewCanvas from "../../player/webgpu-preview-canvas";
import {
	effectiveRange,
	formatSourceTimecode,
	frameNumberAt,
	rangeDurationMs,
	totalFrames,
	type SourceRange,
} from "./source-monitor-model";
import { useSourceMonitorStore } from "./source-monitor-store";
import { engineStore } from "../../engine/engine-core";
import { pointerMediaDragSession } from "../../drag/pointer-media-drag";
import { handleFileUpload } from "@/store/upload-store";
import { SourceMonitorHeader, SourcePatchingPanel, SourceRuler } from "./source-monitor-chrome";
import { SourceActionStrip, SourceInfoRow, SourceTransportRow, SourceViewportOverlays } from "./source-monitor-controls";
import { preferredMediaSrc } from "../../bridge/native-asset-url";
import { MEDIA_DRAG_MIME } from "@/components/shared/media-drop-contract";

export function SourceMonitor() {
	const openSources = useSourceMonitorStore((s) => s.openSources);
	const activeAssetId = useSourceMonitorStore((s) => s.activeAssetId);
	const playing = useSourceMonitorStore((s) => s.playing);
	const error = useSourceMonitorStore((s) => s.error);
	const entry = openSources.find((e) => e.assetId === activeAssetId);
	const markers = entry
		? (engineStore.getState().sourceMarkers ?? []).filter((m) => m.assetId === entry.assetId)
		: [];
	const recent = (engineStore.getState().mediaAssets ?? [])
		.filter(
			(a) =>
				a.sourceReview?.lastOpenedAtMs != null &&
				!openSources.some((o) => o.assetId === a.id),
		)
		.sort(
			(a, b) =>
				(b.sourceReview?.lastOpenedAtMs ?? 0) - (a.sourceReview?.lastOpenedAtMs ?? 0),
		)
		.slice(0, 8);
	const stillRequestedFor = useRef<string | null>(null);
	const [showSafe, setShowSafe] = useState(false);
	const [showGrid, setShowGrid] = useState(false);
	const rootRef = useRef<HTMLDivElement | null>(null);
	const openSource = useSourceMonitorStore((s) => s.openSource);

	// Drag-to-open (plan §6.3, added after operator qualification showed
	// double-click alone was undiscoverable): a Media-panel pointer drag
	// released over this panel opens that asset in Source. Capture phase
	// so we read the active payload before the drag session settles;
	// drops on the timeline are unaffected (they never land inside this
	// panel's rect, and the timeline zone does not cover it).
	useEffect(() => {
		const onPointerUp = (e: PointerEvent) => {
			const snap = pointerMediaDragSession.getSnapshot();
			if (snap.status !== "active" || !snap.payload) return;
			const el = rootRef.current;
			if (!el) return;
			const r = el.getBoundingClientRect();
			if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) {
				return;
			}
			const id = snap.payload.id;
			if (typeof id !== "string" || id.length === 0) return;
			const name = typeof snap.payload.name === "string" ? snap.payload.name : "Clip";
			void openSource(id, name);
		};
		window.addEventListener("pointerup", onPointerUp, true);
		return () => window.removeEventListener("pointerup", onPointerUp, true);
	}, [openSource]);

	const selectSource = useSourceMonitorStore((s) => s.selectSource);
	const closeSource = useSourceMonitorStore((s) => s.closeSource);
	const togglePlay = useSourceMonitorStore((s) => s.togglePlay);
	const shuttle = useSourceMonitorStore((s) => s.shuttle);
	const seek = useSourceMonitorStore((s) => s.seek);
	const stepFrame = useSourceMonitorStore((s) => s.stepFrame);
	const setInPoint = useSourceMonitorStore((s) => s.setInPoint);
	const setOutPoint = useSourceMonitorStore((s) => s.setOutPoint);
	const clearMarks = useSourceMonitorStore((s) => s.clearMarks);
	const goToIn = useSourceMonitorStore((s) => s.goToIn);
	const goToOut = useSourceMonitorStore((s) => s.goToOut);
	const addMarker = useSourceMonitorStore((s) => s.addMarker);
	const gotoNextMarker = useSourceMonitorStore((s) => s.gotoNextMarker);
	const gotoPrevMarker = useSourceMonitorStore((s) => s.gotoPrevMarker);
	const removeMarker = useSourceMonitorStore((s) => s.removeMarker);
	const patching = useSourceMonitorStore((s) => s.patching);
	const setPatching = useSourceMonitorStore((s) => s.setPatching);
	const insertSelection = useSourceMonitorStore((s) => s.insertSelection);
	const overwriteSelection = useSourceMonitorStore((s) => s.overwriteSelection);

	const hasSession = Boolean(entry?.sessionId);
	const index = entry ? openSources.findIndex((e) => e.assetId === entry.assetId) : -1;
	const range: SourceRange = entry
		? effectiveRange(entry.inMs, entry.outMs, entry.durationMs)
		: { fromMs: 0, toMs: 0 };

	const patchTracks = (() => {
		const st = engineStore.getState();
		const seq = st.sequences[st.rootSequenceId];
		if (!seq) return [];
		return seq.trackIds
			.map((id) => st.tracks[id])
			.filter(Boolean)
			.map((t) => ({
				id: t.id,
				type: t.type,
				locked: t.locked,
				pairedTrackId: t.pairedTrackId,
				order: t.order,
				name: t.name,
			}));
	})();

	const dragPayloadFor = (streamKind: "video" | "audio") => {
		if (!entry) return null;
		const upload = (engineStore.getState().uploads ?? []).find(
			(u) => u.id === entry.assetId,
		);
		if (!upload) return null;
		const playable =
			preferredMediaSrc({ nativePath: upload.nativePath, objectUrl: upload.objectUrl }) ||
			upload.objectUrl ||
			"";
		return JSON.stringify({
			id: upload.id,
			kind: "media",
			type: streamKind === "audio" ? "audio" : upload.type,
			fileType: streamKind === "audio" ? "audio" : upload.type,
			src: playable,
			name: upload.fileName,
			nativePath: upload.nativePath,
			duration: upload.duration ?? entry.durationMs / 1000,
			durationMs: entry.durationMs,
			sourceInMs: range.fromMs,
			sourceOutMs: range.toMs,
			width: upload.width || entry.width || 1920,
			height: upload.height || entry.height || 1080,
			fps: upload.fps || entry.fps || 30,
			streamKind,
		});
	};
	const onDragStartFor =
		(streamKind: "video" | "audio") =>
		(e: React.DragEvent<HTMLButtonElement>) => {
			const payload = dragPayloadFor(streamKind);
			if (!payload) {
				e.preventDefault();
				return;
			}
			e.dataTransfer.setData(MEDIA_DRAG_MIME, payload);
			e.dataTransfer.setData("text/plain", payload);
			e.dataTransfer.effectAllowed = "copy";
		};

	const handleCanvasReady = () => {
		// Fresh attach: ask Rust for a still at the restored position so the
		// monitor paints immediately instead of waiting for a transport event.
		if (!entry?.sessionId || stillRequestedFor.current === entry.sessionId) return;
		stillRequestedFor.current = entry.sessionId;
		void seek(entry.positionMs);
	};

	const onKeyDown = (e: React.KeyboardEvent) => {
		const target = e.target as HTMLElement;
		if (
			target.tagName === "INPUT" ||
			target.tagName === "SELECT" ||
			target.tagName === "TEXTAREA" ||
			target.isContentEditable
		) {
			return;
		}
		if (!hasSession) return;
		const key = e.key.toLowerCase();
		if (key === "j") void shuttle(-1);
		else if (key === "l") void shuttle(1);
		else if (key === "k") void useSourceMonitorStore.getState().pause();
		else if (key === "m" && e.shiftKey && e.altKey) void gotoPrevMarker();
		else if (key === "m" && e.shiftKey) void gotoNextMarker();
		else if (key === "m") addMarker();
		else if (key === ",") void insertSelection();
		else if (key === ".") void overwriteSelection();
		else if (key === "i" && !e.shiftKey) setInPoint();
		else if (key === "o" && !e.shiftKey) setOutPoint();
		else if (key === "i" && e.shiftKey) void goToIn();
		else if (key === "o" && e.shiftKey) void goToOut();
		else if (key === "arrowleft") void stepFrame(e.shiftKey ? -10 : -1);
		else if (key === "arrowright") void stepFrame(e.shiftKey ? 10 : 1);
		else if (key === "home") void seek(0);
		else if (key === "end" && entry) void seek(entry.durationMs);
		else if (key === " ") {
			e.preventDefault();
			void togglePlay();
		} else {
			return;
		}
		e.preventDefault();
	};

	const fps = entry?.fps ?? 0;
	const tc = (ms?: number) => formatSourceTimecode(ms, fps);

	return (
		<div
			ref={rootRef}
			tabIndex={0}
			onKeyDown={onKeyDown}
			onDragOver={(e) => {
				if (e.dataTransfer.types.includes("Files")) e.preventDefault();
			}}
			onDrop={(e) => {
				const files = Array.from(e.dataTransfer.files ?? []);
				if (!files.length) return;
				e.preventDefault();
				void handleFileUpload(files).then((report) => {
					const first = report.uploaded[0];
					if (first) void openSource(first.id, first.fileName);
				});
			}}
			onMouseDown={(e) => e.currentTarget.focus()}
			aria-label="Source Monitor"
			className="flex h-full min-h-0 select-none flex-col outline-none focus-visible:ring-1 focus-visible:ring-[#8B78D6]/50"
		>
			<SourceMonitorHeader
				entryName={entry ? entry.name : null}
				openSources={openSources}
				recent={recent}
				activeAssetId={activeAssetId}
				index={index}
				onSelect={(id) => void selectSource(id)}
				onOpenRecent={(id, name) => void openSource(id, name)}
				onPrev={() => void selectSource(openSources[index - 1].assetId)}
				onNext={() => void selectSource(openSources[index + 1].assetId)}
			/>

			{/* Viewport */}
			<div className="relative min-h-0 flex-1 overflow-hidden bg-black">
				{entry?.availability === "online" && entry.sessionId ? (
					<>
					<WebGPUPreviewCanvas
						key={entry.sessionId}
						stream="source"
						sequenceWidth={entry.width || 1920}
						sequenceHeight={entry.height || 1080}
						displayMode="fit"
						onCanvasReady={handleCanvasReady}
					/>
					<SourceViewportOverlays showGrid={showGrid} showSafe={showSafe} />
					</>
				) : entry?.availability === "audio-only" ? (
					<div className="flex h-full flex-col items-center justify-center gap-2 text-center">
						<Music className="h-8 w-8 text-muted-foreground/50" />
						<div className="px-4 text-[11px] text-muted-foreground">
							Audio asset — press play to audition; waveform review in Phase 4
						</div>
					</div>
				) : entry?.availability === "offline" ? (
					<div className="flex h-full flex-col items-center justify-center gap-2 text-center">
						<Film className="h-8 w-8 text-muted-foreground/50" />
						<div className="px-4 text-[11px] font-medium text-red-400">Media offline</div>
						<div className="max-w-[240px] truncate px-4 text-[10px] text-muted-foreground" title={error ?? undefined}>
							{error ?? "Source file not found — relink it from the Media panel"}
						</div>
					</div>
				) : (
					<div className="flex h-full flex-col items-center justify-center gap-2 text-center">
						<Film className="h-8 w-8 text-muted-foreground/50" />
						<div className="px-4 text-[11px] text-muted-foreground">
							Double-click a media asset to open it here,
							or drag a file onto this panel
						</div>
					</div>
				)}
			</div>

			{/* Timecode / preview-quality row */}
			<SourceInfoRow
				currentTc={entry ? tc(entry.positionMs) : "00:00:00:00"}
				durationTc={entry ? tc(entry.durationMs) : "00:00:00:00"}
				inTc={tc(entry?.inMs)}
				outTc={tc(entry?.outMs)}
				selTc={entry ? formatSourceTimecode(rangeDurationMs(range), fps) : tc(undefined)}
				frameText={`Frame ${entry ? frameNumberAt(entry.positionMs, fps) : "--"} / ${entry ? totalFrames(entry.durationMs, fps) : "--"}`}
				hasSession={hasSession}
				showSafe={showSafe}
				showGrid={showGrid}
				onToggleSafe={() => setShowSafe((v) => !v)}
				onToggleGrid={() => setShowGrid((v) => !v)}
			/>

			{/* Ruler */}
			<div className="shrink-0 px-2 pt-1.5">
				<SourceRuler
					positionMs={entry?.positionMs ?? 0}
					durationMs={entry?.durationMs ?? 0}
					range={range}
					onSeek={(ms) => void seek(ms)}
					markers={markers.map((m) => ({
						id: m.id,
						positionMs: m.positionMs,
						label: m.name ?? "Marker",
					}))}
					onMarkerSeek={(ms) => void seek(ms)}
					onMarkerDelete={(id) => removeMarker(id)}
				/>
			</div>

			{/* Transport */}
			<SourceTransportRow
				playing={playing}
				hasSession={hasSession}
				onGoToIn={() => void goToIn()}
				onGoToOut={() => void goToOut()}
				onStepBack={() => void stepFrame(-1)}
				onStepFwd={() => void stepFrame(1)}
				onPlayToggle={() => void togglePlay()}
			/>

			{/* Editing action strip */}
			<SourceActionStrip
				canEdit={hasSession && entry?.availability !== "offline"}
				draggable={hasSession}
				onInsert={() => void insertSelection()}
				onOverwrite={() => void overwriteSelection()}
				onSetIn={setInPoint}
				onSetOut={setOutPoint}
				onAddMarker={addMarker}
				onClearMarks={clearMarks}
				onDragStartVideo={onDragStartFor("video")}
				onDragStartAudio={onDragStartFor("audio")}
			/>

			{/* Source patching (Phase 3) */}
			{entry && entry.availability !== "offline" && (
				<SourcePatchingPanel
					streams={entry.streams ?? []}
					tracks={patchTracks}
					patching={patching}
					onChange={setPatching}
				/>
			)}

			{error && entry?.availability === "online" && (
				<div className="shrink-0 truncate px-2 pb-1.5 text-[10px] text-red-400" title={error}>
					{error}
				</div>
			)}
		</div>
	);
}

export default SourceMonitor;
