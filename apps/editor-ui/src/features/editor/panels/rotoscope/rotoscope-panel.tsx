"use client";

import React, {
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import Draggable from "react-draggable";
import {
	Scissors,
	X,
	GripVertical,
	Brush,
	Eraser,
	MousePointer2,
	Loader2,
	Check,
	AlertTriangle,
	ChevronRight,
	Undo2,
	ImageDown,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import {
	Tooltip,
	TooltipContent,
	TooltipProvider,
	TooltipTrigger,
} from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { type Clip } from "../../engine/engine-core";
import {
	useEngineDispatch,
	useEngineSelector,
} from "../../engine/engine-provider";
import { usePanelVisibility } from "../../panel-visibility-context";
import {
	selectRotoscopePanelOpen,
	selectRotoscopePanelPosition,
	selectActiveClip,
} from "../../engine/selectors";
import {
	setRotoscopePanelOpen,
	setRotoscopePanelPosition,
} from "../../engine/commands";
import {
	RotoscopeEngineClient,
	analysisDimensions,
	getMatteFrameByIndex,
	ClipFrameProvider,
	createSet,
	upsertMatteFrame,
	deriveFinalMatte,
	generateMaskPreview,
	newCommandId,
	commandCoversFrame,
	MediaPipeSegmentationEngine,
	runCompatCheck,
	DEFAULT_WASM_BASE_URL,
	DEFAULT_SELFIE_MODEL_URL,
	type RotoscopeState,
	type MatteSetMeta,
	type RotoscopeCommand,
	type MaskPreviewMode,
	type CompatReport,
} from "@/features/editor/rotoscope/browser";
import { invalidateMatteVersion } from "@/features/editor/rotoscope/render/matte-source";
import { applyRotoscopeToTimeline } from "../../rotoscope/integration";

function hashString(s: string): string {
	let h = 0;
	for (let i = 0; i < s.length; i++) h = (Math.imul(31, h) + s.charCodeAt(i)) | 0;
	return (h >>> 0).toString(16);
}

type Phase = "no-source" | "mask" | "edit";

const RotoscopePanel: React.FC = () => {
	const dispatch = useEngineDispatch();
	const { togglePanelAnimated } = usePanelVisibility();
	const open = useEngineSelector(selectRotoscopePanelOpen);
	const savedPos = useEngineSelector(selectRotoscopePanelPosition);
	const activeClip = useEngineSelector(selectActiveClip);
	const tracks = useEngineSelector((s) => (s as unknown as { tracks?: Record<string, { clips: Clip[] }> }).tracks);
	const playhead = useEngineSelector((s) => ((s as { ui?: { playheadTime?: number } }).ui?.playheadTime ?? 0));

	const [offline, setOffline] = useState<boolean | null>(null);
	const [startError, setStartError] = useState<string | null>(null);

	const [phase, setPhase] = useState<Phase>("no-source");
	const [matteSetId, setMatteSetId] = useState<string | null>(null);
	const [matteVersion] = useState(1);
	const [proc, setProc] = useState<RotoscopeState>("idle");
	const [progress, setProgress] = useState(0);
	const [error, setError] = useState<string | null>(null);

	const [brushMode, setBrushMode] = useState<"add" | "erase">("add");
	const [brushSize, setBrushSize] = useState(24);
	const [brushOpacity, setBrushOpacity] = useState(0.9);
	const [brushFeather, setBrushFeather] = useState(true);
	const [previewMode, setPreviewMode] = useState<MaskPreviewMode>("overlay");
	const [commands, setCommands] = useState<RotoscopeCommand[]>([]);
	const [currentFrame, setCurrentFrame] = useState(0);

	const nodeRef = useRef<HTMLDivElement | null>(null);
	const previewCanvasRef = useRef<HTMLCanvasElement | null>(null);
	const providerRef = useRef<ClipFrameProvider | null>(null);
	const engineRef = useRef<MediaPipeSegmentationEngine | null>(null);
	const engineReadyRef = useRef(false);
	const drawingRef = useRef<{ x: number; y: number }[] | null>(null);

	// Offline / engine-availability probe (UI hint only; the matting itself is local).
	useEffect(() => {
		if (!open) return;
		let cancelled = false;
		const sample = document.createElement("canvas");
		sample.width = 2;
		sample.height = 2;
		runCompatCheck(sample, { wasmBaseUrl: DEFAULT_WASM_BASE_URL, selfieModelUrl: DEFAULT_SELFIE_MODEL_URL })
			.then((r: CompatReport) => {
				if (!cancelled) setOffline(!(r.cpuDelegate || r.gpuDelegate));
			})
			.catch(() => !cancelled && setOffline(true));
		return () => {
			cancelled = true;
		};
	}, [open]);

	// Resolve the source clip: the active video clip, or the source of an existing subject clip.
	const sourceClip = useMemo<Clip | null>(() => {
		if (!activeClip) return null;
		const anyClip = activeClip as unknown as {
			type?: string;
			isRotoscopeSubject?: boolean;
			details?: { rotoscopeSourceClipId?: string; src?: string; width?: number; height?: number; sourceFps?: number };
		};
		if (anyClip.type === "video" && anyClip.isRotoscopeSubject && anyClip.details?.rotoscopeSourceClipId) {
			const srcId = anyClip.details.rotoscopeSourceClipId;
			for (const t of Object.values(tracks ?? {})) {
				const f = t.clips.find((c) => c.id === srcId);
				if (f) return f as unknown as Clip;
			}
			return null;
		}
		if (anyClip.type === "video" && !anyClip.isRotoscopeSubject) return activeClip;
		return null;
	}, [activeClip, tracks]);

	const geom = useMemo(() => {
		if (!sourceClip) return null;
		const d = (sourceClip as unknown as { details?: Record<string, unknown> }).details ?? {};
		const w = (d.width as number) ?? 1280;
		const h = (d.height as number) ?? 720;
		const fps = (d.sourceFps as number) > 0 ? (d.sourceFps as number) : 30;
		const sourceTrimFrom = (sourceClip.trim?.from ?? 0) / 1000;
		const segFrom = (sourceClip.display?.from ?? 0) / 1000;
		const segTo = (sourceClip.display?.to ?? sourceClip.display?.from ?? 0) / 1000;
		const durationSec = Math.max(0.1, segTo - segFrom);
		const totalFrames = Math.max(1, Math.round(fps * durationSec));
		const ad = analysisDimensions(w, h, 1280);
		const src = d.src as string | undefined;
		return { w, h, fps, sourceTrimFrom, segFrom, segTo, durationSec, totalFrames, aw: ad.width, ah: ad.height, src };
	}, [sourceClip]);

	// Reset session state when the source clip changes.
	useEffect(() => {
		setMatteSetId(null);
		setCommands([]);
		setProc("idle");
		setProgress(0);
		setError(null);
		setPhase(sourceClip ? "mask" : "no-source");
	}, [sourceClip]);

	// Track the frame under the playhead (segment-local).
	useEffect(() => {
		if (!geom) return;
		const local = Math.round((playhead / 1000 - geom.segFrom) * geom.fps);
		setCurrentFrame(Math.min(geom.totalFrames - 1, Math.max(0, local)));
	}, [playhead, geom]);

	// Keep a frame provider for the source clip (analysis resolution, segment-aligned).
	useEffect(() => {
		if (!geom?.src || !open) {
			providerRef.current = null;
			return;
		}
		providerRef.current = new ClipFrameProvider(geom.src, geom.w, geom.h, 1280, geom.sourceTrimFrom);
		return () => {
			providerRef.current = null;
		};
	}, [geom?.src, geom?.sourceTrimFrom, open]);

	const buildMeta = (setId: string): MatteSetMeta => ({
		setId,
		clipId: sourceClip!.id,
		sourceHash: geom?.src ? hashString(geom.src) : setId,
		version: matteVersion,
		sourceWidth: geom!.w,
		sourceHeight: geom!.h,
		analysisWidth: geom!.aw,
		analysisHeight: geom!.ah,
		fps: geom!.fps,
		totalFrames: geom!.totalFrames,
		createdAt: Date.now(),
		updatedAt: Date.now(),
	});

	const renderPreview = async () => {
		if (!geom || !providerRef.current || matteSetId == null) return;
		try {
			const bmp = await providerRef.current.getFrame(currentFrame, geom.fps);
			const c = document.createElement("canvas");
			c.width = geom.aw;
			c.height = geom.ah;
			const ctx = c.getContext("2d");
			if (!ctx) return;
			ctx.drawImage(bmp, 0, 0);
			const videoFrameData = ctx.getImageData(0, 0, geom.aw, geom.ah);
			const base = await getMatteFrameByIndex(matteSetId, currentFrame);
			const baseAlpha = base?.alpha ?? null;
		const finalAlpha = baseAlpha
			? deriveFinalMatte(baseAlpha, geom.aw, geom.ah, commands.filter((cc) => commandCoversFrame(cc, currentFrame)), currentFrame)
			: baseAlpha;
			const out = generateMaskPreview(videoFrameData, finalAlpha, previewMode, geom.aw, geom.ah);
			const pc = previewCanvasRef.current;
			if (pc) {
				pc.width = geom.aw;
				pc.height = geom.ah;
				pc.getContext("2d")!.putImageData(out, 0, 0);
			}
		} catch {
			/* transient frame-skip */
		}
	};

	// Re-render preview on the relevant changes.
	useEffect(() => {
		if (open && phase === "edit") void renderPreview();
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [open, phase, matteSetId, currentFrame, previewMode, commands]);

		const closePanel = () => {
		if (togglePanelAnimated) togglePanelAnimated("rotoscopePanel");
		else dispatch(setRotoscopePanelOpen(false));
	};

	const autoMaskFrame = async (local = currentFrame) => {
		if (!geom || !sourceClip || !providerRef.current) return;
		setProc("analyzing");
		setError(null);
		const setId = matteSetId ?? `rotoscope-${sourceClip.id}-${Date.now()}`;
		if (!matteSetId) setMatteSetId(setId);
		const meta = buildMeta(setId);
		await createSet(meta);
		try {
			const bmp = await providerRef.current.getFrame(local, geom.fps);
			if (!engineRef.current) {
				engineRef.current = new MediaPipeSegmentationEngine(
					{ wasmBaseUrl: DEFAULT_WASM_BASE_URL, selfieModelUrl: DEFAULT_SELFIE_MODEL_URL, analysisWidth: geom.aw, analysisHeight: geom.ah },
					{ mode: "image", delegate: "cpu" },
				);
			}
			if (!engineReadyRef.current) {
				const res = await engineRef.current.initialize();
				if (!res.available) throw new Error(res.reason ?? "segmentation engine init failed");
				engineReadyRef.current = true;
			}
			const { alpha } = await engineRef.current.processFrame({ frame: bmp, timestampMs: (local / geom.fps) * 1000 });
			await upsertMatteFrame({
				setId,
				version: matteVersion,
				frameIndex: local,
				alpha,
				analysisWidth: geom.aw,
				analysisHeight: geom.ah,
				fps: geom.fps,
				totalFrames: geom.totalFrames,
				status: "ready",
			});
			invalidateMatteVersion(setId, matteVersion);
			setProc("ready");
			setPhase("edit");
			await renderPreview();
		} catch (e) {
			setError(String(e instanceof Error ? e.message : e));
			setProc("error");
		}
	};

	const autoMaskAll = async () => {
		if (!geom || !sourceClip || !providerRef.current) return;
		setProc("processing");
		setProgress(0);
		setError(null);
		const setId = matteSetId ?? `rotoscope-${sourceClip.id}-${Date.now()}`;
		if (!matteSetId) setMatteSetId(setId);
		const meta = buildMeta(setId);
		await createSet(meta);
		const client = new RotoscopeEngineClient(
			{ analysisWidth: geom.aw, analysisHeight: geom.ah, wasmBaseUrl: DEFAULT_WASM_BASE_URL, selfieModelUrl: DEFAULT_SELFIE_MODEL_URL },
			providerRef.current,
		);
		try {
			const initRes = await client.init(0, geom.fps);
			if (initRes && "unavailable" in initRes) throw new Error((initRes as { unavailable: string }).unavailable);
			await client.processRange(
				{
					setId,
					clipId: sourceClip.id,
					sourceHash: geom.src ? hashString(geom.src) : setId,
					fps: geom.fps,
					totalFrames: geom.totalFrames,
					sourceWidth: geom.w,
					sourceHeight: geom.h,
				},
				{
					onState: (s) => setProc(s),
					onChunkPersisted: () => setProgress((p) => Math.min(1, p + 1 / Math.max(1, Math.ceil(geom!.totalFrames / 90)))),
					onError: (m) => {
						setError(m);
						setProc("error");
					},
				},
			);
			setProgress(1);
			setProc("ready");
			setPhase("edit");
			await renderPreview();
		} catch (e) {
			setError(String(e instanceof Error ? e.message : e));
			setProc("error");
		} finally {
			client.dispose?.();
		}
	};

	const bakeFrame = async (cmds: RotoscopeCommand[]) => {
		if (!geom || matteSetId == null) return;
		const base = await getMatteFrameByIndex(matteSetId, currentFrame);
		if (!base) return;
		const finalAlpha = deriveFinalMatte(base.alpha, geom.aw, geom.ah, cmds, currentFrame);
		await upsertMatteFrame({
			setId: matteSetId,
			version: matteVersion,
			frameIndex: currentFrame,
			alpha: finalAlpha,
			analysisWidth: geom.aw,
			analysisHeight: geom.ah,
			fps: geom.fps,
			totalFrames: geom.totalFrames,
			status: "edited",
		});
		invalidateMatteVersion(matteSetId, matteVersion);
		await renderPreview();
	};

	const pointerToNorm = (e: React.PointerEvent<HTMLCanvasElement>) => {
		const rect = e.currentTarget.getBoundingClientRect();
		const x = (e.clientX - rect.left) / rect.width;
		const y = (e.clientY - rect.top) / rect.height;
		return { x, y };
	};

	const onCanvasPointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
		if (!matteSetId) return;
		e.currentTarget.setPointerCapture(e.pointerId);
		drawingRef.current = [pointerToNorm(e)];
	};

	const onCanvasPointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
		if (!drawingRef.current) return;
		drawingRef.current.push(pointerToNorm(e));
	};

	const onCanvasPointerUp = async (e: React.PointerEvent<HTMLCanvasElement>) => {
		if (!drawingRef.current || !geom || matteSetId == null) {
			drawingRef.current = null;
			return;
		}
		const pts = drawingRef.current;
		drawingRef.current = null;
		(e.currentTarget as Element).releasePointerCapture?.(e.pointerId);
		const stroke: RotoscopeCommand = {
			id: newCommandId(),
			kind: "brushStroke",
			scope: { kind: "current", frameIndex: currentFrame },
			type: brushMode,
			brushSize,
			opacity: brushOpacity,
			feather: brushFeather ? Math.max(2, Math.round(brushSize * 0.15)) : 0,
			points: pts.map((p) => [p.x, p.y] as [number, number]),
			createdAt: Date.now(),
		};
		const next = [...commands, stroke];
		setCommands(next);
		await bakeFrame(next);
	};

	const undo = async () => {
		const own = commands.filter((c) => commandCoversFrame(c, currentFrame));
		if (own.length === 0) return;
		const last = own[own.length - 1];
		const next = commands.filter((c) => c.id !== last.id);
		setCommands(next);
		await bakeFrame(next);
	};

	const applyToTimeline = () => {
		if (!sourceClip || matteSetId == null || !geom) return;
		applyRotoscopeToTimeline({
			sourceVideoClipId: sourceClip.id,
			sourceTrackId: sourceClip.trackId,
			matteSetId,
			matteVersion,
			sourceVideoSrc: geom.src ?? "",
			width: geom.w,
			height: geom.h,
			durationSec: geom.durationSec,
			fps: geom.fps,
		});
		closePanel();
	};

	const exportPng = () => {
		const pc = previewCanvasRef.current;
		if (!pc) return;
		pc.toBlob((b) => {
			if (!b) return;
			const a = document.createElement("a");
			a.href = URL.createObjectURL(b);
			a.download = `rotoscope-frame-${currentFrame}.png`;
			a.click();
		});
	};

	if (!open) return null;

	const busy = proc === "analyzing" || proc === "processing";

	return (
		<Draggable
			handle=".rotoscope-panel-handle"
			nodeRef={nodeRef as React.RefObject<HTMLElement>}
			defaultPosition={savedPos || { x: 0, y: 0 }}
			onStop={(_, data) => dispatch(setRotoscopePanelPosition(data.x, data.y))}
			bounds="parent"
		>
			<div
				ref={nodeRef}
				className="absolute top-6 right-6 z-50 w-[1180px] max-w-[98vw] h-[820px] max-h-[92vh] overflow-hidden rounded-2xl border border-border bg-card/95 text-card-foreground shadow-2xl backdrop-blur flex flex-col"
				style={{ pointerEvents: "auto" }}
			>
				<TooltipProvider delayDuration={250}>
					<div className="rotoscope-panel-handle flex items-center justify-between gap-2 px-4 py-2.5 border-b border-border cursor-move bg-muted/40 select-none">
						<div className="flex items-center gap-2">
							<GripVertical className="w-4 h-4 text-muted-foreground" />
							<Scissors className="w-4 h-4 text-primary" />
							<span className="text-[12px] font-semibold tracking-wide text-foreground">Rotoscope</span>
							{offline === false && (
								<span className="ml-1 inline-flex items-center gap-1 rounded-full bg-emerald-500/10 border border-emerald-500/30 px-1.5 py-0.5 text-[9px] font-medium text-emerald-700 dark:text-emerald-300">
									<span className="w-1.5 h-1.5 rounded-full bg-emerald-500" /> engine ready
								</span>
							)}
							{offline === true && (
								<span className="ml-1 inline-flex items-center gap-1 rounded-full bg-amber-500/10 border border-amber-500/30 px-1.5 py-0.5 text-[9px] font-medium text-amber-700 dark:text-amber-300">
									<span className="w-1.5 h-1.5 rounded-full bg-amber-500" /> engine unavailable
								</span>
							)}
						</div>
						<Tooltip>
							<TooltipTrigger asChild>
								<Button
									size="icon"
									variant="ghost"
									onClick={closePanel}
									aria-label="Close rotoscope panel"
									className="h-7 w-7 text-muted-foreground hover:text-foreground hover:bg-muted"
								>
									<X className="w-4 h-4" />
								</Button>
							</TooltipTrigger>
							<TooltipContent side="bottom">Close (Esc)</TooltipContent>
						</Tooltip>
					</div>

					{offline === true && (
						<div className="px-4 py-2 border-b border-amber-500/30 bg-amber-500/10 flex items-center gap-2 text-[11px] text-amber-700 dark:text-amber-200">
							<AlertTriangle className="w-3.5 h-3.5 text-amber-600 dark:text-amber-400 shrink-0" />
							<span className="font-medium">Rotoscope engine unavailable in this browser.</span>
							{startError && (
								<span className="text-destructive/90 truncate max-w-[280px]" title={startError}>
									{startError}
								</span>
							)}
						</div>
					)}

					<div className="flex-1 min-h-0 overflow-y-auto">
						{error && (
							<div className="mx-4 mt-3 rounded-md bg-destructive/10 border border-destructive/30 px-2 py-1.5 text-destructive text-[10px]">
								{error}
							</div>
						)}

						{phase === "no-source" && (
							<div className="h-full flex items-center justify-center p-8">
								<div className="max-w-sm text-center space-y-3">
									<div className="mx-auto w-10 h-10 rounded-full bg-muted border border-border flex items-center justify-center">
										<Scissors className="w-4 h-4 text-muted-foreground" />
									</div>
									<div className="text-[13px] font-medium text-foreground">Select a video clip on the timeline</div>
									<div className="text-[11px] text-muted-foreground">
										Click a video clip in the timeline, then open Rotoscope from the Window menu. The selected clip is the one that will be rotoscoped.
									</div>
								</div>
							</div>
						)}

						{phase !== "no-source" && (
							<div className="grid grid-cols-[1fr_320px] gap-0 h-full">
								<div className="p-4 border-r border-border overflow-y-auto flex flex-col gap-3">
									<div className="flex items-center justify-between gap-2">
										<div className="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">
											{phase === "edit" && matteSetId ? "Refine mask" : "Auto-mask"}
										</div>
										<div className="text-[10px] text-muted-foreground">
											frame {currentFrame + 1} / {geom?.totalFrames ?? 0}
										</div>
									</div>

									{phase === "mask" && (
										<div className="flex flex-wrap gap-2">
											<Button size="sm" className="h-9" onClick={() => void autoMaskFrame()} disabled={busy || !providerRef.current}>
												<MousePointer2 className="w-3.5 h-3.5 mr-2" /> Auto Mask Frame
											</Button>
											<Button size="sm" variant="outline" className="h-9" onClick={() => void autoMaskAll()} disabled={busy || !providerRef.current}>
												<Scissors className="w-3.5 h-3.5 mr-2" /> Auto Mask All Frames
											</Button>
										</div>
									)}

									{busy && (
										<div className="flex items-center gap-2 text-[11px] text-muted-foreground">
											<Loader2 className="w-4 h-4 animate-spin" />
											<span>Running on-device segmentation… no upload.</span>
											<div className="ml-2 flex-1 h-1.5 rounded-full bg-muted overflow-hidden">
												<div className="h-full bg-primary" style={{ width: `${Math.round(progress * 100)}%` }} />
											</div>
										</div>
									)}

									<div className="relative rounded-md border border-border overflow-hidden bg-black" style={{ height: "clamp(320px, 52vh, 540px)" }}>
										<canvas
											ref={previewCanvasRef}
											width={geom?.aw ?? 960}
											height={geom?.ah ?? 540}
											onPointerDown={onCanvasPointerDown}
											onPointerMove={onCanvasPointerMove}
											onPointerUp={onCanvasPointerUp}
											onPointerLeave={onCanvasPointerUp}
											className={cn(
												"absolute inset-0 w-full h-full",
												phase === "edit" && matteSetId ? "cursor-crosshair" : "pointer-events-none opacity-60",
											)}
										/>
										{phase !== "edit" && (
											<div className="absolute inset-0 flex items-center justify-center text-[11px] text-muted-foreground">
												Run Auto Mask to preview the cutout.
											</div>
										)}
										<div className="absolute top-2 left-2 px-1.5 py-0.5 rounded bg-background/85 backdrop-blur text-[10px] font-medium text-foreground border border-border">
											{previewMode === "overlay" ? "Mask overlay" : previewMode === "cutout" ? "Cutout" : "Composite"}
										</div>
									</div>

									{phase === "edit" && matteSetId && (
										<div className="flex flex-col gap-3 rounded-md border border-border bg-muted/20 p-3">
											<div className="flex items-center gap-2">
												<span className="text-[10px] uppercase tracking-wider text-muted-foreground font-medium w-12">Brush</span>
												<Button
													size="sm"
													variant={brushMode === "add" ? "default" : "outline"}
													className="h-8"
													onClick={() => setBrushMode("add")}
												>
													<Brush className="w-3.5 h-3.5 mr-1.5" /> Add
												</Button>
												<Button
													size="sm"
													variant={brushMode === "erase" ? "default" : "outline"}
													className="h-8"
													onClick={() => setBrushMode("erase")}
												>
													<Eraser className="w-3.5 h-3.5 mr-1.5" /> Erase
												</Button>
												<Button size="sm" variant="outline" className="h-8 ml-auto" onClick={() => void undo()} disabled={!commands.some((c) => commandCoversFrame(c, currentFrame))}>
													<Undo2 className="w-3.5 h-3.5 mr-1.5" /> Undo
												</Button>
											</div>
											<div className="flex items-center gap-3">
												<span className="text-[10px] text-muted-foreground w-12">Size</span>
												<Slider className="flex-1" min={4} max={120} step={1} value={[brushSize]} onValueChange={(v) => setBrushSize(v[0])} />
												<span className="text-[10px] font-mono w-10 text-right">{brushSize}px</span>
											</div>
											<div className="flex items-center gap-3">
												<span className="text-[10px] text-muted-foreground w-12">Opacity</span>
												<Slider className="flex-1" min={0.1} max={1} step={0.05} value={[brushOpacity]} onValueChange={(v) => setBrushOpacity(v[0])} />
												<span className="text-[10px] font-mono w-10 text-right">{Math.round(brushOpacity * 100)}%</span>
											</div>
											<label className="flex items-center gap-2 text-[10px] text-muted-foreground">
												<input type="checkbox" checked={brushFeather} onChange={(e) => setBrushFeather(e.target.checked)} />
												Feather edges
											</label>
										</div>
									)}
								</div>

								<aside className="p-5 text-[11px] text-muted-foreground space-y-3 bg-muted/30 overflow-y-auto">
									<div className="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">Preview mode</div>
									<div className="flex flex-wrap gap-2">
										{(
											[
												{ id: "overlay", label: "Overlay" },
												{ id: "cutout", label: "Cutout" },
												{ id: "composite", label: "Composite" },
											] as { id: MaskPreviewMode; label: string }[]
										).map((m) => (
											<Button
												key={m.id}
												size="sm"
												variant={previewMode === m.id ? "default" : "outline"}
												className="h-8"
												onClick={() => setPreviewMode(m.id)}
											>
												{m.label}
											</Button>
										))}
									</div>

									<div className="text-[10px] uppercase tracking-wider text-muted-foreground font-medium pt-1">Source clip</div>
									<div className="rounded-md border border-border bg-card p-3">
										<div className="text-[12px] font-medium text-foreground truncate">{sourceClip?.name}</div>
										<div className="text-[10px] text-muted-foreground mt-1">
											{geom ? Math.round(geom.durationSec * 10) / 10 + "s … " + geom.fps + " fps" : ""}
										</div>
									</div>

									<div className="text-[10px] uppercase tracking-wider text-muted-foreground font-medium pt-1">Workflow</div>
									<p className="leading-relaxed">
										<span className="text-foreground font-medium">Auto Mask Frame</span> segments the current playhead frame.{" "}
										<span className="text-foreground font-medium">Auto Mask All</span> processes the whole clip in chunks. Then{" "}
										<span className="text-foreground font-medium">paint</span> to add or erase mask, and{" "}
										<span className="text-foreground font-medium">Apply to Timeline</span> to drop a cut-out subject over the original.
									</p>

									<div className="flex flex-col gap-2 pt-1">
										<Button className="w-full" onClick={applyToTimeline} disabled={!matteSetId}>
											<ChevronRight className="w-3.5 h-3.5 mr-2" /> Apply to timeline
										</Button>
										<Button variant="outline" className="w-full" onClick={exportPng} disabled={!matteSetId}>
											<ImageDown className="w-3.5 h-3.5 mr-2" /> Export frame PNG
										</Button>
										{phase === "mask" && (
											<Button variant="ghost" className="w-full" onClick={() => void autoMaskAll()} disabled={busy}>
												<Check className="w-3.5 h-3.5 mr-2" /> Auto-detect whole clip
											</Button>
										)}
									</div>
								</aside>
							</div>
						)}
					</div>

					<div className="px-4 py-2 border-t border-border flex items-center justify-between text-[10px] text-muted-foreground bg-muted/30">
						<span className="truncate">{sourceClip ? sourceClip.name : "no source"}</span>
						{matteSetId && <span className="font-mono ml-2 truncate max-w-[200px]">{matteSetId}</span>}
					</div>
				</TooltipProvider>
			</div>
		</Draggable>
	);
};

export default RotoscopePanel;
