/**
 * source-monitor-controller.ts
 *
 * All Source Monitor state, playback authority, view configuration, drop
 * handling and donor-style edit commands. The panel is a pure renderer of
 * this controller, so every behaviour is shared by one testable surface.
 *
 * Playback authority remains the HTMLMediaElement: no state machine here
 * guesses a frame while the element is the clock (repo rule, afbecc68).
 */
import { getDragData } from "@/components/shared/drag-data";
import { beginPointerMediaDrag, pointerMediaDragSession } from "../drag/pointer-media-drag";
import { applyMediaDropEffect, hasFileDrag, readMediaDragPayload, type MediaDragPayload } from "@/components/shared/media-drop-contract";
import { formatFrameTimecode as formatTimecode } from "@/lib/format/time";
import { type UploadedFile, placeMediaDrop } from "@/store/upload-store";
import { extractAudioOnly, extractVideoOnly } from "../utils/media-extraction";
import { toast } from "sonner";
import { nanoid } from "nanoid";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type DragEvent as ReactDragEvent, type PointerEvent as ReactPointerEvent } from "react";
import { usePanelSelection } from "../editor";
import { engineStore } from "../engine/engine-core";
import { resolveOverwrite } from "../engine/commands";
import { dispatchEditorCommands } from "../bridge/dispatch-facade";
import { nativePersistenceClient } from "../bridge/native-persistence-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { canHandleSurfaceShortcut } from "../hooks/surface-shortcut-guard";
import { loadSourceWaveformPeaks } from "./source-monitor-audio";
import { useSourceMonitorActions } from "./source-monitor-actions";
import {
	DEFAULT_FPS, displayedResolution,
	effectiveZoom, formatSourceTimecode, frameMarkers, isUsableInOut,
	resolutionScale, selectedDurationFrames,
	type SourceDisplayMode, type SourceGuide, type SourceMarker, type SourceMediaType,
	type SourceResolutionKey, type SourceZoom, type WaveformPeak,
} from "./source-monitor-model";
import { RGBA_FILTERS, normalizeSourceMediaType, sourceNumberField, sourceTextField, type RgbaFilter } from "./source-monitor-input";
import { planRippleShift, planRippleSplits, sequencePlayheadMs, sourceRangeMs } from "./source-monitor-edit";

export function useSourceMonitor() {
	const { selectedPanel, setSelectedPanel } = usePanelSelection();
	// If the Source panel is hidden while selected, its keydown listener is
	// removed but `selectedPanel` would stay "source" forever — leaving NO
	// surface owning Space/arrows/I/O/M. Release ownership on unmount.
	const selectedPanelRef = useRef(selectedPanel);
	selectedPanelRef.current = selectedPanel;
	useEffect(() => () => {
		if (selectedPanelRef.current === "source") setSelectedPanel(null);
	}, [setSelectedPanel]);
	const mediaRef = useRef<HTMLMediaElement | null>(null);
	const canvasRef = useRef<HTMLCanvasElement | null>(null);
	const stageRef = useRef<HTMLDivElement | null>(null);
	const playheadRef = useRef<HTMLDivElement>(null);
	const timecodeRef = useRef<HTMLSpanElement>(null);
	const frameCounterRef = useRef<HTMLSpanElement>(null);
	const displayedFrameRef = useRef(-1);
	const setMediaElement = useCallback((element: HTMLMediaElement | null) => { mediaRef.current = element; }, []);

	const [playing, setPlaying] = useState(false);
	const [duration, setDuration] = useState(0);
	const [sourceFps, setSourceFps] = useState(DEFAULT_FPS);
	const [inFrame, setInFrame] = useState<number | null>(null);
	const [outFrame, setOutFrame] = useState<number | null>(null);
	const [sourceSrc, setSourceSrc] = useState<string | null>(null);
	const [sourceName, setSourceName] = useState("");
	const [sourceAssetId, setSourceAssetId] = useState<string | null>(null);
	const [sourceNativePath, setSourceNativePath] = useState<string | undefined>(undefined);
	const [sourceMediaType, setSourceMediaType] = useState<SourceMediaType | null>(null);
	const [sourceType, setSourceType] = useState<"video" | "audio" | null>(null);
	const [dragOver, setDragOver] = useState(false);
	const [extracting, setExtracting] = useState<"audio" | "video" | null>(null);
	const [videoDimensions, setVideoDimensions] = useState<{ width: number; height: number } | null>(null);
	const [muted, setMuted] = useState(false);
	const [markers, setMarkers] = useState<SourceMarker[]>([]);
	const [guides, setGuides] = useState<SourceGuide[]>([]);
	const [zoom, setZoom] = useState<SourceZoom>(null);
	const [viewport, setViewport] = useState({ width: 0, height: 0 });
	const [playbackResolution, setPlaybackResolution] = useState<SourceResolutionKey>("half");
	const [pausedResolution, setPausedResolution] = useState<SourceResolutionKey>("full");
	const [highQualityPlayback, setHighQualityPlayback] = useState(false);
	const [displayMode, setDisplayMode] = useState<SourceDisplayMode>("composite");
	const [showRulers, setShowRulers] = useState(false);
	const [showGuides, setShowGuides] = useState(false);
	const [guidesLocked, setGuidesLocked] = useState(false);
	const [safeMargins, setSafeMargins] = useState(false);
	const [waveformPeaks, setWaveformPeaks] = useState<WaveformPeak[] | null>(null);
	const [waveformLoading, setWaveformLoading] = useState(false);

	const totalFrames = Math.floor(duration * sourceFps);
	const inFrameClamped = inFrame !== null ? Math.min(inFrame, totalFrames) : null;
	const outFrameClamped = outFrame !== null ? Math.min(outFrame, totalFrames) : null;
	const hasSource = !!sourceSrc && totalFrames > 0;
	const inSec = inFrameClamped !== null ? inFrameClamped / sourceFps : 0;
	// Inclusive out frame: frame N means "through the end of frame N".
	const outSec = outFrameClamped !== null ? Math.min((outFrameClamped + 1) / sourceFps, duration) : duration;
	const selectedFrames = selectedDurationFrames(totalFrames, inFrameClamped, outFrameClamped);
	const scale = effectiveZoom(zoom, videoDimensions, viewport);
	const activeResolution = displayedResolution(playing, playbackResolution, pausedResolution, highQualityPlayback);
	const canvasMode = sourceType === "video" && activeResolution !== "full";
	const channelMode = RGBA_FILTERS.includes(displayMode as RgbaFilter) ? displayMode as RgbaFilter : null;
	const showWaveform = sourceType === "audio" || displayMode === "audioWaveform" || displayMode === "videoAndWaveform";
	const canShowWaveform = sourceMediaType === "audio" || sourceMediaType === "video";
	const getWaveformPlayhead = useCallback(
		() => (mediaRef.current?.currentTime ?? 0) / (duration > 0 ? duration : 1),
		[duration],
	);

	useLayoutEffect(() => {
		const node = stageRef.current;
		if (!node || typeof ResizeObserver === "undefined") return;
		const observer = new ResizeObserver(() => setViewport({ width: node.clientWidth, height: node.clientHeight }));
		observer.observe(node);
		setViewport({ width: node.clientWidth, height: node.clientHeight });
		return () => observer.disconnect();
	}, []);

	const handleLoadedMetadata = useCallback((element: HTMLMediaElement) => {
		if (Number.isFinite(element.duration)) setDuration(element.duration);
		if (element instanceof HTMLVideoElement && element.videoWidth > 0) {
			setVideoDimensions({ width: element.videoWidth, height: element.videoHeight });
		}
	}, []);

	const showFrameAt = useCallback((time: number) => {
		if (!hasSource) return;
		const frame = Math.min(totalFrames, Math.floor(time * sourceFps + 1e-7));
		if (displayedFrameRef.current === frame) return;
		displayedFrameRef.current = frame;
		if (playheadRef.current) playheadRef.current.style.transform = `translateX(${frame / totalFrames * 100}%)`;
		if (timecodeRef.current) timecodeRef.current.textContent = formatTimecode(frame, sourceFps);
		if (frameCounterRef.current) frameCounterRef.current.textContent = `Frame ${frame} / ${totalFrames}`;
	}, [hasSource, sourceFps, totalFrames]);

	useLayoutEffect(() => {
		displayedFrameRef.current = -1;
		showFrameAt(mediaRef.current?.currentTime ?? 0);
	}, [sourceSrc, showFrameAt]);

	const syncMediaPosition = useCallback((element: HTMLMediaElement) => showFrameAt(element.currentTime), [showFrameAt]);

	useEffect(() => {
		if (!playing) return;
		const element = mediaRef.current;
		if (!element) return;
		let frameRequest: number;
		const tick = () => {
			if (element !== mediaRef.current || element.paused || element.ended) return;
			const loopEnd = Math.min((outFrameClamped! + 1) / sourceFps, duration);
			if (isUsableInOut(inFrameClamped, outFrameClamped) && element.currentTime >= loopEnd) {
				element.currentTime = inFrameClamped! / sourceFps;
			}
			syncMediaPosition(element);
			frameRequest = requestAnimationFrame(tick);
		};
		frameRequest = requestAnimationFrame(tick);
		return () => cancelAnimationFrame(frameRequest);
	}, [playing, inFrameClamped, outFrameClamped, sourceFps, duration, syncMediaPosition]);

	useEffect(() => {
		if (!canvasMode || sourceType !== "video" || !sourceSrc) return;
		const canvas = canvasRef.current;
		const element = mediaRef.current;
		const context = canvas?.getContext("2d");
		if (!canvas || !(element instanceof HTMLVideoElement) || !context) return;
		let frameRequest = 0;
		const factor = resolutionScale(activeResolution);
		const draw = () => {
			if (element.readyState >= 2 && element.videoWidth > 0) {
				const width = Math.max(1, Math.floor(element.videoWidth * factor));
				const height = Math.max(1, Math.floor(element.videoHeight * factor));
				if (canvas.width !== width || canvas.height !== height) { canvas.width = width; canvas.height = height; }
				context.drawImage(element, 0, 0, width, height);
			}
			frameRequest = requestAnimationFrame(draw);
		};
		draw();
		return () => cancelAnimationFrame(frameRequest);
	}, [canvasMode, sourceSrc, sourceType, activeResolution]);

	useEffect(() => {
		if (!showWaveform || !sourceSrc) { setWaveformPeaks(null); setWaveformLoading(false); return; }
		let cancelled = false;
		setWaveformLoading(true);
		void loadSourceWaveformPeaks(sourceSrc, sourceMediaType, inSec, outSec).then((peaks) => {
			if (cancelled) return;
			setWaveformPeaks(peaks);
			setWaveformLoading(false);
		});
		return () => { cancelled = true; };
	}, [showWaveform, sourceSrc, sourceMediaType, inSec, outSec]);

	const {
		toggleMute, handlePause, handleEnded, togglePlay, stepFrame,
		setIn, setOut, clearInOut, goToFrame, goToIn, goToOut, addMarker,
	} = useSourceMonitorActions({
		mediaRef, sourceFps, duration, totalFrames, inFrameClamped, outFrameClamped,
		syncMediaPosition, setPlaying, setMuted, setInFrame, setOutFrame, setMarkers,
	});

	const insertToTimeline = useCallback(async (kind: "add" | "insert" | "overwrite", fileType?: "audio" | "video") => {
		if (!sourceSrc || !sourceMediaType || extracting !== null) return;
		// Do not steal keyboard ownership from the Program monitor: inserting
		// into the timeline must leave preview/timeline transport sequential.
		const range = sourceRangeMs(duration * 1000, inFrameClamped, outFrameClamped, sourceFps);
		if ("error" in range) { toast.error(range.error); return; }
		let mediaType: SourceMediaType = fileType ?? sourceMediaType;
		let insertionSrc = sourceSrc;
		// Upload duration stays the FULL source duration unless an extraction
		// produces a new file. The absolute In/Out range is passed separately;
		// clamping it to a trimmed upload would silently shorten the clip.
		let insertionDuration = duration;
		let insertionRange = { sourceInMs: range.sourceInMs, sourceOutMs: range.sourceOutMs };
		setExtracting(mediaType === "audio" || mediaType === "video" ? mediaType : null);
		try {
			if (sourceType === "video" && (mediaType === "audio" || mediaType === "video")) {
				const extracted = mediaType === "audio"
					? await extractAudioOnly(sourceSrc, inSec, outSec)
					: await extractVideoOnly(sourceSrc, inSec, outSec, videoDimensions?.width, videoDimensions?.height);
				mediaType = extracted.type;
				insertionSrc = extracted.url;
				insertionDuration = extracted.duration;
				insertionRange = { sourceInMs: 0, sourceOutMs: extracted.duration * 1000 };
			} else if (mediaType !== sourceMediaType) {
				throw new Error("Only video sources can be extracted as another media type.");
			}
			const upload: UploadedFile = {
				id: sourceAssetId ?? nanoid(), fileName: sourceName || "Clip", filePath: insertionSrc,
				fileSize: 0, contentType: mediaType, type: mediaType, objectUrl: insertionSrc,
				nativePath: insertionSrc === sourceSrc ? sourceNativePath : undefined,
				status: "completed", progress: 100, createdAt: Date.now(), duration: insertionDuration,
				width: videoDimensions?.width ?? 1920, height: videoDimensions?.height ?? 1080,
				fps: insertionSrc === sourceSrc ? sourceFps : DEFAULT_FPS,
			};
			let playhead: number | undefined;
			if (kind !== "add") {
				const current = sequencePlayheadMs(engineStore.getState());
				if (current === null) { toast.error("Open a sequence before inserting from Source."); return; }
				playhead = current;
			}
			const afterPlacement = kind === "add" ? undefined : async (clipIds: readonly string[]) => {
				const ids = [...clipIds];
				const startMs = playhead ?? 0;
				// Fail closed: an edit must not ripple/overwrite a timeline that
				// moved while the audio companion was being extracted.
				const placed = ids.map((id) => engineStore.getState().clips[id]).filter(Boolean);
				if (placed.length === 0 || placed.some((clip) => Math.abs(clip.display.from - startMs) > 0.5)) {
					toast.error("Source edit could not be completed — the timeline changed during placement. Retry the edit.");
					return;
				}
				if (kind === "overwrite") {
					const applied = await dispatchEditorCommands([resolveOverwrite(ids)]);
					if (applied === false) toast.error("The native store rejected the Overwrite. The timeline was restored.");
					return;
				}
				const lockPredicate = (trackId: string) => engineStore.getState().tracks[trackId]?.locked === true;
				const splits = planRippleSplits(engineStore.getState().clips as any, ids, startMs, lockPredicate);
				if (splits.length) {
					const applied = await dispatchEditorCommands(splits);
					if (applied === false) { toast.error("The native store rejected the Insert. The timeline was restored."); return; }
					// Hydration is the identity reconciliation boundary: the
					// splits above minted LOCAL segment ids locally and
					// DIFFERENT ids natively. planRippleShift below re-reads
					// state and would aim its shifts at local-only ids (the
					// native move would miss/decline). Re-adopt native truth
					// first so every id used from here is the native one.
					// Inserted clip ids are unaffected (caller-minted in
					// ADD_CLIP payloads, identical on both legs).
					const nativeProject = await nativePersistenceClient.getProject();
					if (nativeProject) await hydrateFromNativeProject(nativeProject);
				}
				// Re-read after splitting so a newly created tail is rippled too.
				const shifts = planRippleShift(engineStore.getState().clips as any, ids, startMs, insertionRange.sourceOutMs - insertionRange.sourceInMs, lockPredicate);
				if (shifts.length) {
					const applied = await dispatchEditorCommands(shifts);
					if (applied === false) toast.error("The native store rejected the Insert ripple. The timeline was restored.");
				}
			};
			const result = await placeMediaDrop({
				upload, range: insertionRange, dropTimeMs: playhead,
				placementMode: kind === "add" ? "gapFit" : "exact", afterPlacement,
			});
			if (!result.success) throw new Error(result.error ?? "Could not add source to timeline");
		} catch (error) {
			toast.error(error instanceof Error ? error.message : "Could not add source to timeline");
		} finally {
			setExtracting(null);
		}
	}, [sourceSrc, sourceMediaType, sourceName, sourceAssetId, sourceNativePath, sourceFps, duration,
		inFrameClamped, outFrameClamped, inSec, outSec, videoDimensions, sourceType, extracting, setSelectedPanel]);

	const buildDragPayload = useCallback((fileType?: string) => {
		if (!sourceSrc || !sourceMediaType) return null;
		const ft = fileType || sourceMediaType;
		return {
			kind: "media", type: ft, mediaType: ft, id: sourceAssetId ?? undefined,
			src: sourceSrc, nativePath: sourceNativePath, name: sourceName, fileType: ft,
			duration, durationMs: duration * 1000,
			sourceInMs: inSec * 1000, sourceOutMs: outSec * 1000,
			trimFrom: inSec, trimTo: outSec,
			hasInOut: inFrameClamped !== null && outFrameClamped !== null,
			width: videoDimensions?.width ?? 1920, height: videoDimensions?.height ?? 1080, fps: sourceFps,
		};
	}, [sourceSrc, sourceMediaType, sourceName, sourceAssetId, sourceNativePath, sourceFps, duration, inSec, outSec, inFrameClamped, outFrameClamped, videoDimensions]);

	const handlePointerDown = useCallback((e: ReactPointerEvent) => {
		// Scrubbing, ruler/guide dragging and the waveform canvas own their
		// pointer capture. Starting a second media-drag session on the wrapper
		// steals that capture and turns a scrub into an accidental clip drop.
		const target = e.target;
		if (target instanceof Element && target.closest('[data-no-media-drag], canvas, button, input, select, textarea, a, [role="slider"]')) return;
		const payload = buildDragPayload();
		if (payload) beginPointerMediaDrag(e, payload as unknown as MediaDragPayload, "source");
	}, [buildDragPayload]);
	const handlePointerCancel = useCallback(() => pointerMediaDragSession.cancel(), []);
	const handleDragOver = useCallback((e: ReactDragEvent) => {
		e.stopPropagation();
		const payload = readMediaDragPayload(e.dataTransfer, getDragData());
		const playableSrc = typeof payload?.src === "string" && payload.src.length > 0 ? payload.src
			: typeof payload?.details?.src === "string" && payload.details.src.length > 0 ? payload.details.src : null;
		applyMediaDropEffect(e, playableSrc !== null || hasFileDrag(e.dataTransfer));
		setDragOver(true);
	}, []);
	const handleDragLeave = useCallback((e: ReactDragEvent) => {
		e.preventDefault(); e.stopPropagation(); setDragOver(false);
	}, []);
	const handleDrop = useCallback((e: ReactDragEvent) => {
		e.preventDefault(); e.stopPropagation(); setDragOver(false); setSelectedPanel("source");
		const item = readMediaDragPayload(e.dataTransfer, getDragData());
		const itemSrc = sourceTextField(item?.src) ?? sourceTextField(item?.details?.src);
		if (item && itemSrc) {
			const mediaType = normalizeSourceMediaType(item.mediaType ?? item.fileType ?? item.type);
			if (!mediaType) return;
			if (mediaType !== "video" && mediaType !== "audio" && mediaType !== "image") {
				toast.error("This clip type cannot be opened in Source.");
				return;
			}
			const durationMs = sourceNumberField(item.durationMs);
			const durationSec = sourceNumberField(item.duration) ?? sourceNumberField(item.metadata?.duration);
			const dur = durationMs && durationMs > 0 ? durationMs / 1000 : durationSec && durationSec > 0 ? durationSec : 5;
			const fps = mediaType === "video" ? sourceNumberField(item.fps) ?? sourceNumberField(item.metadata?.fps) : null;
			const current = mediaRef.current;
			const alreadyLoaded = current?.getAttribute("src") === itemSrc;
			current?.pause(); setPlaying(false);
			setSourceSrc(itemSrc); setSourceName(sourceTextField(item.name) ?? "Dropped clip");
			setSourceAssetId(sourceTextField(item.id));
			setSourceNativePath(sourceTextField(item.nativePath) ?? sourceTextField(item.details?.nativePath) ?? undefined);
			setSourceMediaType(mediaType);
			setSourceType(mediaType === "audio" ? "audio" : mediaType === "video" ? "video" : null);
			setSourceFps(fps !== null && fps > 0 ? fps : DEFAULT_FPS);
			setInFrame(null); setOutFrame(null); setMarkers([]); setGuides([]);
			setDisplayMode("composite"); setZoom(null);
			if (alreadyLoaded && current && current.readyState >= current.HAVE_METADATA) {
				current.currentTime = 0; handleLoadedMetadata(current);
			} else { setDuration(dur); setVideoDimensions(null); }
			return;
		}
		const files = e.dataTransfer.files;
		if (files.length > 0) {
			const file = files[0];
			if (file.type.startsWith("video/") || file.type.startsWith("audio/")) {
				const url = URL.createObjectURL(file);
				const mediaType: SourceMediaType = file.type.startsWith("video/") ? "video" : "audio";
				mediaRef.current?.pause(); setPlaying(false);
				setSourceSrc(url); setSourceName(file.name); setSourceAssetId(null); setSourceNativePath(undefined);
				setSourceMediaType(mediaType); setSourceType(mediaType); setSourceFps(DEFAULT_FPS);
				setDuration(0); setInFrame(null); setOutFrame(null); setMarkers([]); setGuides([]);
				setDisplayMode("composite"); setZoom(null); setVideoDimensions(null);
			}
		}
	}, [handleLoadedMetadata, setSelectedPanel]);

	useEffect(() => pointerMediaDragSession.registerTarget({
		id: "source-control-pointer-media", kind: "source", canAccept: () => true,
		onHover: () => setDragOver(true), onLeave: () => setDragOver(false),
		onDrop: (_hit, payload) => {
			const serialized = JSON.stringify(payload);
			handleDrop({
				preventDefault: () => undefined, stopPropagation: () => undefined,
				dataTransfer: { getData: (format: string) => format === "application/x-octavius-media" || format === "text/plain" ? serialized : "", files: [] as unknown as FileList },
			} as unknown as ReactDragEvent);
		},
	}), [handleDrop]);

	useEffect(() => {
		const onKeyDown = (e: KeyboardEvent) => {
			if (!sourceSrc) return;
			if ((e.ctrlKey || e.metaKey) && e.altKey && e.shiftKey && selectedPanel === "source") {
				const target = e.target;
				if (!(target instanceof HTMLElement) || !target.closest('input, textarea, select, [contenteditable="true"]')) {
					if (e.key === "1") { e.preventDefault(); e.stopImmediatePropagation(); setZoom(1); return; }
					if (e.key === "0") { e.preventDefault(); e.stopImmediatePropagation(); setZoom(null); return; }
				}
			}
			const key = e.key.toLowerCase();
			const repeatable = key === "arrowleft" || key === "arrowright";
			if (!canHandleSurfaceShortcut(e, "source", selectedPanel, repeatable)) return;
			const claim = () => { e.preventDefault(); e.stopImmediatePropagation(); };
			if (e.shiftKey && key === "i") { claim(); goToIn(); return; }
			if (e.shiftKey && key === "o") { claim(); goToOut(); return; }
			switch (key) {
				case "i": claim(); setIn(); break;
				case "o": claim(); setOut(); break;
				case " ": claim(); togglePlay(); break;
				case "arrowleft": claim(); stepFrame(-1); break;
				case "arrowright": claim(); stepFrame(1); break;
				case "m": claim(); addMarker(); break;
				case ",": if (extracting === null) { claim(); void insertToTimeline("insert"); } break;
				case ".": if (extracting === null) { claim(); void insertToTimeline("overwrite"); } break;
			}
		};
		window.addEventListener("keydown", onKeyDown);
		return () => window.removeEventListener("keydown", onKeyDown);
	}, [sourceSrc, selectedPanel, extracting, setIn, setOut, togglePlay, stepFrame, addMarker, goToIn, goToOut, insertToTimeline]);

	const inPct = totalFrames > 0 && inFrameClamped !== null ? (inFrameClamped / totalFrames) * 100 : null;
	const outPct = totalFrames > 0 && outFrameClamped !== null
		? Math.min(((outFrameClamped + 1) / totalFrames) * 100, 100)
		: null;
	const ticks = frameMarkers(totalFrames);
	const pictureStyle = zoom === null
		? { width: "100%", height: "100%" }
		: { width: Math.max(1, (videoDimensions?.width ?? 1920) * scale), height: Math.max(1, (videoDimensions?.height ?? 1080) * scale) };
	const channelFilter = channelMode ? { filter: `url(#source-channel-${channelMode})` } : undefined;

	return {
		mediaRef, canvasRef, stageRef, playheadRef, timecodeRef, frameCounterRef,
		setMediaElement, handleLoadedMetadata, handlePause, syncMediaPosition, handleEnded,
		playing, setPlaying, duration, sourceFps, sourceSrc, sourceName, sourceType, sourceMediaType,
		videoDimensions, totalFrames, hasSource, dragOver, extracting, muted,
		inFrameClamped, outFrameClamped, inSec, outSec, selectedFrames,
		markers, guides, zoom, playbackResolution, pausedResolution, highQualityPlayback,
		displayMode, showRulers, showGuides, guidesLocked, safeMargins,
		waveformPeaks, waveformLoading, scale, canvasMode, channelMode, showWaveform, canShowWaveform,
		getWaveformPlayhead, inPct, outPct, ticks, pictureStyle, channelFilter,
		toggleMute, togglePlay, stepFrame, setIn, setOut, clearInOut, goToFrame, goToIn, goToOut, addMarker,
		insertToTimeline, handlePointerDown, handlePointerCancel, handleDragOver, handleDragLeave, handleDrop,
		setZoom, setPlaybackResolution, setPausedResolution, setHighQualityPlayback, setDisplayMode,
		setShowRulers, setShowGuides, setGuidesLocked, setSafeMargins, setGuides, setDragOver,
		formatTimecode, formatSourceTimecode,
	};
}
