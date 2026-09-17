"use client";

/**
 * Source Control Panel
 * ────────────────────
 * Independent source monitor with frame-based timeline.
 *
 *  - Drag media from project panel to preview
 *  - Frame-based timeline with In/Out markers on same track
 *  - In/Out playback (loops between { and } when set)
 *  - Insert to timeline (full, audio-only, video-only)
 *  - Keyboard: I = set In, O = set Out, Space = play/pause
 */

import { setDragData } from "@/components/shared/drag-data";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import {
	AudioLines,
	Film,
	Pause,
	Play,
	SkipBack,
	SkipForward,
	Video,
	Volume2,
	VolumeX,
} from "lucide-react";
import { nanoid } from "nanoid";
import { useCallback, useEffect, useRef, useState } from "react";
import { usePanelSelection } from "../editor";
import {
	type Clip,
	type Track,
	addClip,
	addTrack,
	createTrack,
	engineStore,
	selectOrderedTracks,
	setCanvas,
} from "../engine";
import { extractAudioOnly, extractVideoOnly } from "../utils/media-extraction";

const DEFAULT_FPS = 30;

export default function SourceControlPanel() {
	const { selectedPanel } = usePanelSelection();
	const videoRef = useRef<HTMLVideoElement>(null);
	const scrubberRef = useRef<HTMLDivElement>(null);
	const [playing, setPlaying] = useState(false);
	const [duration, setDuration] = useState(0);
	const [currentFrame, setCurrentFrame] = useState(0);
	const [inFrame, setInFrame] = useState<number | null>(null);
	const [outFrame, setOutFrame] = useState<number | null>(null);
	const [sourceSrc, setSourceSrc] = useState<string | null>(null);
	const [sourceName, setSourceName] = useState("");
	const [sourceType, setSourceType] = useState<"video" | "audio" | null>(null);
	const [dragOver, setDragOver] = useState(false);
	const [isScrubbing, setIsScrubbing] = useState(false);
	const [extracting, setExtracting] = useState<"audio" | "video" | null>(null);
	const [videoDimensions, setVideoDimensions] = useState<{
		width: number;
		height: number;
	} | null>(null);
	const [muted, setMuted] = useState(false);
	const animFrameRef = useRef<number | null>(null);

	const totalFrames = Math.floor(duration * DEFAULT_FPS);
	const inFrameClamped =
		inFrame !== null ? Math.min(inFrame, totalFrames) : null;
	const outFrameClamped =
		outFrame !== null ? Math.min(outFrame, totalFrames) : null;

	const handleLoadedMetadata = useCallback(() => {
		if (videoRef.current) {
			setDuration(videoRef.current.duration);
			// Store video dimensions for clip
			if (videoRef.current.videoWidth) {
				setVideoDimensions({
					width: videoRef.current.videoWidth,
					height: videoRef.current.videoHeight,
				});
			}
		}
	}, []);

	const syncFrameFromVideo = useCallback(() => {
		if (!videoRef.current) return;
		const t = videoRef.current.currentTime;
		const frame = Math.floor(t * DEFAULT_FPS);
		setCurrentFrame(frame);

		if (
			inFrameClamped !== null &&
			outFrameClamped !== null &&
			frame >= outFrameClamped
		) {
			videoRef.current.currentTime = inFrameClamped / DEFAULT_FPS;
			setCurrentFrame(inFrameClamped);
		}
	}, [inFrameClamped, outFrameClamped]);

	const startPlaybackLoop = useCallback(() => {
		if (animFrameRef.current) cancelAnimationFrame(animFrameRef.current);
		const loop = () => {
			syncFrameFromVideo();
			if (videoRef.current && !videoRef.current.paused) {
				animFrameRef.current = requestAnimationFrame(loop);
			}
		};
		animFrameRef.current = requestAnimationFrame(loop);
	}, [syncFrameFromVideo]);

	const stopPlaybackLoop = useCallback(() => {
		if (animFrameRef.current) {
			cancelAnimationFrame(animFrameRef.current);
			animFrameRef.current = null;
		}
	}, []);

	useEffect(() => {
		return () => stopPlaybackLoop();
	}, [stopPlaybackLoop]);

	const toggleMute = useCallback(() => {
		const el = videoRef.current;
		if (!el) return;
		const next = !el.muted;
		el.muted = next;
		setMuted(next);
	}, []);

	useEffect(() => {
		if (videoRef.current) videoRef.current.muted = muted;
	}, [sourceSrc, muted]);

	const handleEnded = useCallback(() => {
		if (inFrameClamped !== null && outFrameClamped !== null) {
			if (videoRef.current) {
				videoRef.current.currentTime = inFrameClamped / DEFAULT_FPS;
				setCurrentFrame(inFrameClamped);
				videoRef.current.play();
				setPlaying(true);
				startPlaybackLoop();
			}
		} else {
			setPlaying(false);
			stopPlaybackLoop();
		}
	}, [inFrameClamped, outFrameClamped, startPlaybackLoop, stopPlaybackLoop]);

	const togglePlay = useCallback(async () => {
		const video = videoRef.current;
		if (!video) {
			console.error("No video ref");
			return;
		}

		try {
			if (playing) {
				video.pause();
				setPlaying(false);
				stopPlaybackLoop();
			} else {
				if (inFrameClamped !== null && outFrameClamped !== null) {
					const startTime = inFrameClamped / DEFAULT_FPS;
					video.currentTime = startTime;
					setCurrentFrame(inFrameClamped);
				}
				await video.play();
				setPlaying(true);
				startPlaybackLoop();
			}
		} catch (err) {
			console.error("Play/Pause error:", err);
			setPlaying(false);
			stopPlaybackLoop();
		}
	}, [
		playing,
		inFrameClamped,
		outFrameClamped,
		startPlaybackLoop,
		stopPlaybackLoop,
	]);

	const stepFrame = useCallback(
		(direction: number) => {
			if (!videoRef.current) return;
			videoRef.current.pause();
			setPlaying(false);
			stopPlaybackLoop();
			const newTime = videoRef.current.currentTime + direction / DEFAULT_FPS;
			videoRef.current.currentTime = Math.max(0, Math.min(newTime, duration));
			setCurrentFrame(Math.floor(videoRef.current.currentTime * DEFAULT_FPS));
		},
		[duration, stopPlaybackLoop],
	);

	const setIn = useCallback(() => {
		if (!videoRef.current) return;
		setInFrame(Math.floor(videoRef.current.currentTime * DEFAULT_FPS));
	}, []);

	const setOut = useCallback(() => {
		if (!videoRef.current) return;
		setOutFrame(Math.floor(videoRef.current.currentTime * DEFAULT_FPS));
	}, []);

	const clearInOut = useCallback(() => {
		setInFrame(null);
		setOutFrame(null);
	}, []);

	const goToFrame = useCallback(
		(frame: number) => {
			if (!videoRef.current) return;
			const clamped = Math.max(0, Math.min(frame, totalFrames));
			videoRef.current.currentTime = clamped / DEFAULT_FPS;
			setCurrentFrame(clamped);
		},
		[totalFrames],
	);

	const handleScrubberClick = useCallback(
		(e: React.MouseEvent<HTMLDivElement>) => {
			if (!scrubberRef.current || !videoRef.current) return;
			const rect = scrubberRef.current.getBoundingClientRect();
			const x = e.clientX - rect.left;
			const pct = Math.max(0, Math.min(1, x / rect.width));
			const frame = Math.floor(pct * totalFrames);
			goToFrame(frame);
		},
		[totalFrames, goToFrame],
	);

	const handleScrubberDrag = useCallback(
		(e: React.MouseEvent<HTMLDivElement>) => {
			if (!isScrubbing) return;
			if (!scrubberRef.current || !videoRef.current) return;
			const rect = scrubberRef.current.getBoundingClientRect();
			const x = e.clientX - rect.left;
			const pct = Math.max(0, Math.min(1, x / rect.width));
			const frame = Math.floor(pct * totalFrames);
			goToFrame(frame);
		},
		[isScrubbing, totalFrames, goToFrame],
	);

	const insertToTimeline = useCallback(
		async (fileType?: string) => {
			if (!sourceSrc || !sourceType) return;

			const ft = fileType || sourceType;
			// Use original source without extraction - add directly to timeline
			const inSec = inFrameClamped !== null ? inFrameClamped / DEFAULT_FPS : 0;
			const outSec =
				outFrameClamped !== null ? outFrameClamped / DEFAULT_FPS : duration;
			const clipDur = (outSec - inSec) * 1000;
			const actualDuration = clipDur > 0 ? clipDur : duration * 1000;

			// Use original source directly - no extraction needed
			const finalSrc = sourceSrc;
			const finalDuration = actualDuration / 1000;

			const state = engineStore.getState();
			const orderedTracks = selectOrderedTracks(state);
			const trackType =
				ft === "audio"
					? "audio"
					: ft === "video" || ft === "image"
						? "video"
						: "video";
			let targetTrack = orderedTracks.find((t) => t.type === trackType);

			if (!targetTrack) {
				targetTrack = createTrack(trackType, {
					name: trackType === "audio" ? "A1" : "V1",
					order: orderedTracks.length,
				});
				engineStore.dispatch(addTrack(targetTrack));
			}

			const trackClips = Object.values(state.clips).filter(
				(c) => c?.trackId === targetTrack!.id,
			);
			const startMs =
				trackClips.length > 0
					? Math.max(...trackClips.map((c) => c!.display.to))
					: 0;
			const durationMs = finalDuration * 1000;

			const clipId = nanoid();
			const videoW = videoDimensions?.width || 1920;
			const videoH = videoDimensions?.height || 1080;
			const clip: Clip = {
				id: clipId,
				trackId: targetTrack.id,
				type: ft as "video" | "audio" | "image",
				name: sourceName || "Clip",
				display: { from: startMs, to: startMs + durationMs },
				trim: { from: inSec * 1000, to: inSec * 1000 + durationMs },
				transform: {
					x: 0,
					y: 0,
					scaleX: 1,
					scaleY: 1,
					rotate: 0,
					opacity: 1,
					flipX: false,
					flipY: false,
					anchorX: 0.5,
					anchorY: 0.5,
				},
				details: {
					src: finalSrc,
					width: videoW,
					height: videoH,
					originalWidth: videoW,
					originalHeight: videoH,
					name: sourceName || "Clip",
					duration: finalDuration,
				},
				appliedEffects: [],
				effectIds: [],
				keyframeIds: [],
				sourceFps: DEFAULT_FPS,
				sourceDuration: duration,
				// Soft recovery bounds = the Source-panel In/Out selection actually placed.
				// Advanced (Shift) recovery can still reach [0, duration*1000] master source.
				insertionIn: inSec * 1000,
				insertionOut: inSec * 1000 + durationMs,
			};

			// Note: We do NOT set canvas here to preserve existing project settings
			// The clip details include width/height for proper rendering
			engineStore.dispatch(addClip(clip, targetTrack.id));
		},
		[
			sourceSrc,
			sourceType,
			sourceName,
			duration,
			inFrameClamped,
			outFrameClamped,
			videoDimensions,
		],
	);

	const buildDragPayload = useCallback(
		(fileType?: string) => {
			if (!sourceSrc || !sourceType) return null;
			const ft = fileType || sourceType;
			const inSec = inFrameClamped !== null ? inFrameClamped / DEFAULT_FPS : 0;
			const outSec =
				outFrameClamped !== null ? outFrameClamped / DEFAULT_FPS : duration;

			return {
				type: "track-item",
				src: sourceSrc,
				name: sourceName,
				fileType: ft,
				duration,
				trimFrom: inSec,
				trimTo: outSec,
				hasInOut: inFrameClamped !== null && outFrameClamped !== null,
			};
		},
		[
			sourceSrc,
			sourceType,
			sourceName,
			duration,
			inFrameClamped,
			outFrameClamped,
		],
	);

	const handleDragStart = useCallback(
		(e: React.DragEvent) => {
			const payload = buildDragPayload();
			if (!payload) {
				return;
			}
			setDragData(payload);
			e.dataTransfer.setData("text/plain", JSON.stringify(payload));
			e.dataTransfer.effectAllowed = "copy";
		},
		[buildDragPayload],
	);

	const handleDragOver = useCallback((e: React.DragEvent) => {
		e.preventDefault();
		e.stopPropagation();
		setDragOver(true);
	}, []);

	const handleDragLeave = useCallback((e: React.DragEvent) => {
		e.preventDefault();
		e.stopPropagation();
		setDragOver(false);
	}, []);

	const handleDrop = useCallback(
		(e: React.DragEvent) => {
			e.preventDefault();
			e.stopPropagation();
			setDragOver(false);

			// First, try to parse drag data from project panel
			const data = e.dataTransfer.getData("text/plain");
			if (data) {
				try {
					const item = JSON.parse(data);
					if (item && typeof item === "object" && item.src) {
						// Handle track-item from project panel or internal drag
						const fileType = item.fileType || item.type || "video";
						const isVideo = fileType === "video" || fileType === "image";
						const isAudio = fileType === "audio";

						setSourceSrc(item.src);
						setSourceName(item.name || "Dropped clip");
						setSourceType(isAudio ? "audio" : "video");

						// Set duration from metadata (in seconds)
						const dur = item.duration || item.metadata?.duration || 5;
						setDuration(dur);

						// Clear video dimensions - will be set when metadata loads
						setVideoDimensions(null);

						setInFrame(null);
						setOutFrame(null);
						setCurrentFrame(0);
						setPlaying(false);
						stopPlaybackLoop();
						if (videoRef.current) {
							videoRef.current.currentTime = 0;
							videoRef.current.load();
						}
						return;
					}
				} catch {
					// Not JSON, continue to file drop
				}
			}

			// Fall back to file drop from file system
			const files = e.dataTransfer.files;
			if (files.length > 0) {
				const file = files[0];
				if (file.type.startsWith("video/") || file.type.startsWith("audio/")) {
					const url = URL.createObjectURL(file);
					setSourceSrc(url);
					setSourceName(file.name);
					setSourceType(file.type.startsWith("video/") ? "video" : "audio");
					setInFrame(null);
					setOutFrame(null);
					setVideoDimensions(null);
					setCurrentFrame(0);
					setPlaying(false);
					stopPlaybackLoop();
					if (videoRef.current) videoRef.current.currentTime = 0;
				}
			}
		},
		[stopPlaybackLoop],
	);

	useEffect(() => {
		const handleKeyDown = (e: KeyboardEvent) => {
			if (!sourceSrc) return;
			if (selectedPanel !== "source") return;
			if (
				e.target instanceof HTMLInputElement ||
				e.target instanceof HTMLTextAreaElement
			)
				return;
			switch (e.key.toLowerCase()) {
				case "i":
					e.preventDefault();
					setIn();
					break;
				case "o":
					e.preventDefault();
					setOut();
					break;
				case " ":
					e.preventDefault();
					togglePlay();
					break;
				case "arrowleft":
					e.preventDefault();
					stepFrame(-1);
					break;
				case "arrowright":
					e.preventDefault();
					stepFrame(1);
					break;
			}
		};
		window.addEventListener("keydown", handleKeyDown);
		return () => window.removeEventListener("keydown", handleKeyDown);
	}, [sourceSrc, selectedPanel, setIn, setOut, togglePlay, stepFrame]);

	const formatTimecode = (frame: number) => {
		const totalSec = frame / DEFAULT_FPS;
		const h = Math.floor(totalSec / 3600);
		const m = Math.floor((totalSec % 3600) / 60);
		const s = Math.floor(totalSec % 60);
		const f = frame % DEFAULT_FPS;
		return `${h.toString().padStart(2, "0")}:${m.toString().padStart(2, "0")}:${s.toString().padStart(2, "0")}:${f.toString().padStart(2, "0")}`;
	};

	const playheadPct = totalFrames > 0 ? (currentFrame / totalFrames) * 100 : 0;
	const inPct =
		totalFrames > 0 && inFrameClamped !== null
			? (inFrameClamped / totalFrames) * 100
			: null;
	const outPct =
		totalFrames > 0 && outFrameClamped !== null
			? (outFrameClamped / totalFrames) * 100
			: null;

	const frameMarkers = [];
	const markerInterval = Math.max(1, Math.floor(totalFrames / 20));
	for (let f = 0; f <= totalFrames; f += markerInterval) {
		frameMarkers.push(f);
	}

	return (
		<div className="studio-panel flex flex-col h-full overflow-hidden">
			<div className="flex items-center justify-between px-3 py-1.5 border-b border-[rgba(255,255,255,0.04)]">
				<span className="text-[11px] font-medium text-foreground/90 normal-case">
					Source: {sourceName || "No clip selected"}
				</span>
			</div>

			<div
				className={cn(
					"relative flex-1 bg-black/55 flex items-center justify-center min-h-[120px] transition-colors px-3 py-3",
					dragOver && "bg-blue-500/10 ring-2 ring-blue-400/50 ring-inset",
				)}
				onDragOver={handleDragOver}
				onDragLeave={handleDragLeave}
				onDrop={handleDrop}
			>
				{sourceSrc && sourceType === "video" ? (
					<div
						className="w-full h-full relative overflow-hidden rounded-lg"
						draggable
						onDragStart={handleDragStart}
					>
						<video
							ref={videoRef}
							src={sourceSrc}
							className="w-full h-full object-contain cursor-pointer"
							playsInline
							onLoadedMetadata={handleLoadedMetadata}
							onEnded={handleEnded}
							onClick={togglePlay}
						/>
					</div>
				) : sourceSrc && sourceType === "audio" ? (
					<div
						className="flex flex-col items-center gap-3 text-muted-foreground cursor-grab"
						draggable
						onDragStart={handleDragStart}
					>
						<AudioLines className="w-12 h-12 opacity-30" />
						<span className="text-xs">{sourceName}</span>
						<audio
							ref={videoRef as any}
							src={sourceSrc}
							onLoadedMetadata={handleLoadedMetadata}
							onEnded={handleEnded}
						/>
					</div>
				) : (
					<div className="flex flex-col items-center gap-2 text-muted-foreground">
						<Film className="w-10 h-10 opacity-20" />
						<span className="text-[10px]">Drop media here</span>
					</div>
				)}
			</div>

			{/* Frame-based timeline */}
			<div className="px-3 py-1.5 border-t border-[rgba(255,255,255,0.04)]">
				{/* Timecode display — centered current stays anchored; sides hidden when no source */}
				{(() => {
					const hasSource = !!sourceSrc && totalFrames > 0;
					return (
						<div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 mb-1">
							<span className={`studio-timecode text-[10px] tabular-nums justify-self-start ${hasSource ? "text-primary" : "opacity-0 pointer-events-none"}`}>
								{hasSource ? formatTimecode(inFrameClamped ?? 0) : "--:--:--:--"}
							</span>
							<span className="studio-timecode text-[16px] text-foreground tabular-nums font-medium justify-self-center text-center">
								{formatTimecode(currentFrame)}
							</span>
							<span className={`studio-timecode text-[10px] tabular-nums justify-self-end ${hasSource ? "text-primary" : "opacity-0 pointer-events-none"}`}>
								{hasSource ? formatTimecode(outFrameClamped ?? totalFrames) : "--:--:--:--"}
							</span>
						</div>
					);
				})()}

				{/* Frame ruler with tick marks */}
				<div
					ref={scrubberRef}
					className="relative h-6 bg-[#18181D] rounded-full cursor-pointer select-none overflow-hidden border border-[rgba(255,255,255,0.04)]"
					onClick={handleScrubberClick}
					onMouseDown={(e) => {
						setIsScrubbing(true);
						handleScrubberClick(e);
					}}
					onMouseMove={handleScrubberDrag}
					onMouseUp={() => setIsScrubbing(false)}
					onMouseLeave={() => setIsScrubbing(false)}
				>
					{/* In/Out range highlight */}
					{inPct !== null && outPct !== null && (
						<div
							className="absolute top-0 bottom-0 bg-primary/15"
							style={{
								left: `${inPct}%`,
								width: `${outPct - inPct}%`,
							}}
						/>
					)}

					{/* Frame tick marks */}
					{frameMarkers.map((f) => {
						const pct = (f / totalFrames) * 100;
						const isSecond = f % DEFAULT_FPS === 0;
						return (
							<div
								key={f}
								className="absolute bottom-0 bg-muted-foreground/45"
								style={{
									left: `${pct}%`,
									width: "1px",
									height: isSecond ? "8px" : "4px",
								}}
							/>
						);
					})}

					{/* In marker */}
					{inPct !== null && (
						<div
							className="absolute top-0 bottom-0 w-[2px] bg-primary"
							style={{ left: `${inPct}%`, transform: "translateX(-1px)" }}
						>
							<div className="absolute -top-0.5 left-1/2 -translate-x-1/2 w-1.5 h-1 bg-primary rounded-sm" />
						</div>
					)}

					{/* Out marker */}
					{outPct !== null && (
						<div
							className="absolute top-0 bottom-0 w-[2px] bg-primary"
							style={{ left: `${outPct}%`, transform: "translateX(-1px)" }}
						>
							<div className="absolute -top-0.5 left-1/2 -translate-x-1/2 w-1.5 h-1 bg-primary rounded-sm" />
						</div>
					)}

					{/* Playhead */}
					<div
						className="absolute top-0 bottom-0 w-[2px] bg-primary transition-none"
						style={{ left: `${playheadPct}%`, transform: "translateX(-1px)" }}
					>
						<div className="absolute -top-0.5 left-1/2 -translate-x-1/2 w-2.5 h-1.5 bg-primary rounded-sm" />
					</div>
				</div>

				{/* Frame number */}
				<div className="flex items-center justify-between mt-0.5">
					<span className="text-[9px] text-muted-foreground">0</span>
					<span className="text-[9px] text-muted-foreground">
						Frame {currentFrame} / {totalFrames}
					</span>
					<span className="text-[9px] text-muted-foreground">
						{totalFrames}
					</span>
				</div>
			</div>

			{/* Transport controls */}
			<div className="flex items-center justify-center gap-1 px-2 py-1.5 border-t border-[rgba(255,255,255,0.04)]">
				<Button
					variant="ghost"
					size="sm"
					className="h-7 w-7 shrink-0 font-mono text-[10px] rounded-md hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground text-[#9A9AA3]"
					onClick={setIn}
					title="Set In Point (I)"
				>
					[
				</Button>
				<Button
					variant="ghost"
					size="icon"
					className="h-7 w-7 shrink-0 rounded-md hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground text-[#9A9AA3]"
					onClick={() => stepFrame(-1)}
					title="Previous Frame (Left)"
				>
					<SkipBack className="w-3 h-3" />
				</Button>
				<Button
					variant="ghost"
					size="icon"
					className="h-7 w-7 shrink-0 rounded-md hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground text-[#9A9AA3]"
					onClick={togglePlay}
					title="Play/Pause (Space)"
				>
					{playing ? (
						<Pause className="w-3 h-3" />
					) : (
						<Play className="w-3 h-3" />
					)}
				</Button>
				<Button
					variant="ghost"
					size="icon"
					className="h-7 w-7 shrink-0 rounded-md hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground text-[#9A9AA3]"
					onClick={() => stepFrame(1)}
					title="Next Frame (Right)"
				>
					<SkipForward className="w-3 h-3" />
				</Button>
				<Button
					variant="ghost"
					size="sm"
					className="h-7 w-7 shrink-0 font-mono text-[10px] rounded-md hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground text-[#9A9AA3]"
					onClick={setOut}
					title="Set Out Point (O)"
				>
					]
				</Button>
				<div className="w-px h-4 bg-[rgba(255,255,255,0.08)] mx-0.5" />
				<Button
					variant="ghost"
					size="icon"
					className="h-6 w-6 shrink-0"
					disabled={!sourceSrc || extracting !== null}
					onClick={() => insertToTimeline("audio")}
					title="Extract audio only"
				>
					{extracting === "audio" ? (
						<div className="w-3.5 h-3.5 border-2 border-gray-400 border-t-transparent rounded-full animate-spin" />
					) : (
						<Volume2 className="w-3.5 h-3.5" />
					)}
				</Button>
				<Button
					variant="ghost"
					size="icon"
					className="h-6 w-6 shrink-0"
					disabled={!sourceSrc || extracting !== null}
					onClick={() => insertToTimeline("video")}
					title="Extract video only"
				>
					<Video className="w-3.5 h-3.5" />
				</Button>
				<div className="w-px h-4 bg-[rgba(255,255,255,0.08)] mx-0.5" />
				<Button
					variant="ghost"
					size="icon"
					className="h-6 w-6 shrink-0"
					disabled={!sourceSrc}
					onClick={toggleMute}
					title={muted ? "Unmute (Source)" : "Mute (Source)"}
				>
					{muted ? (
						<VolumeX className="w-3.5 h-3.5" />
					) : (
						<Volume2 className="w-3.5 h-3.5" />
					)}
				</Button>
			</div>
		</div>
	);
}
