/**
 * webgl-transition-compositor.tsx
 * Canvas overlay that composites two clips using the WebGL transition engine.
 *
 * Architecture:
 * - Pre-warms the WebGL engine and off-screen videos before the overlap starts
 * - During overlap: captures both clips' frames, uploads to reusable GPU textures,
 *   runs the transition shader, blits result to visible canvas
 * - Clears canvas when playhead exits overlap
 *
 * Performance: Uses reusable texture slots (uploadToSlot) to avoid ~24MB/frame
 * of GPU allocation churn. Caches uniform locations in shader programs.
 */

import React, { useRef, useEffect, useCallback, useMemo } from "react";
import { createTransitionEngine, TransitionEngine } from "../render/transition-engine";
import { getClipSourceElement, getClipContainerStyles } from "./get-clip-source";
import { trackRaf, untrackRaf } from "./playback-resource-counters";
import { REGISTERED_TRANSITION_KINDS } from "../render/transition-shaders";
import { encodeTransitionParams } from "../transitions/params";
import { getTransitionDef } from "../data/video-transitions";
import { useEngineSelector } from "../engine/engine-provider";
import {
  selectTransitions,
  selectAllClips,
  selectCanvasSize,
  selectFps,
} from "../engine/selectors";
import {
  computeTransitionOverlap,
  type TransitionOverlap,
} from "../engine/transition-overlap";
import {
  transitionIntervalMs,
  type Transition,
  type TransitionPlacement,
  type TransitionSource,
} from "../engine/engine-core";
import {
  buildAdjustedIncoming,
  buildAdjustedOutgoing,
  computeIncomingSourceTimeAt,
  computeSourceTime,
  frameMs,
  sourceTimesWithinOneFrame,
  domSourceFrameTime,
} from "../engine/transition-context";
import { createTextureStateMachine, type TextureStateMachine } from "../engine/texture-state-machine";
import { dbg, dbgThrottled, tickFrame } from "../utils/debug-logger";
import { rafMonitor } from "../render/raf-monitor";
import { DiagLevel } from "../render/diagnostics";
import {
  transitionDebug,
  isTransitionDebugEnabled,
  FrameBudgetDetector,
  captureResourceSnapshot,
  logResourceSnapshot,
  transitionPerfStats,
  logVideoState,
  type FrameTiming,
} from "../render/transition-debug";
import { handoffTelemetry, noteDomBElement, resetDomBTracking } from "./handoff-telemetry";

// Module-level proof that THIS bundle is the one executing. Fires once on
// import (independent of any transition activation), so its presence/absence
// is a clean test of whether the running app includes the latest code.
if (isTransitionDebugEnabled()) {
  console.log("[Transition:MODULE-LOADED] webgl-transition-compositor.tsx");
}

function getClipSrc(clipId: string, clips: { id: string; details: Record<string, unknown> }[]): string | null {
  const clip = clips.find(c => c.id === clipId);
  if (!clip) return null;
  return (clip.details?.src as string) || null;
}

/**
 * Build the overlap model for a single transition from its placement + sources.
 *
 * - BETWEEN: real incoming clip, delegating to computeTransitionOverlap.
 * - IN / OUT: the incoming side is black — windows come straight from the
 *   transition interval ([from, from+duration) or [to-duration, to)).
 */
function buildTransitionOverlap(
  placement: TransitionPlacement,
  transition: Pick<Transition, "alignment" | "durationMs">,
  outgoing: TransitionSource & { type: "clip" },
  incoming: TransitionSource & { type: "clip" } | null,
): TransitionOverlap | null {
  const alignment = transition.alignment ?? "center";

  if (placement === "BETWEEN") {
    if (!incoming) return null;
    return computeTransitionOverlap(
      alignment,
      transition.durationMs,
      outgoing.clip.display.to,
      outgoing.clip,
      incoming.clip,
    );
  }

  // Edge transition: incoming side is black.
  const interval = transitionIntervalMs(
    placement,
    alignment,
    transition.durationMs,
    outgoing.clip as any,
  );
  const presentationWindow = { start: interval.start, end: interval.end };
  return {
    presentationWindow,
    renderWindow: {
      status: "renderable" as const,
      start: interval.start,
      end: interval.end,
      duration: transition.durationMs,
    },
    handles: { left: transition.durationMs, right: transition.durationMs },
    requestedDuration: transition.durationMs,
    cut: placement === "OUT" ? outgoing.clip.display.to : outgoing.clip.display.from,
    isActive(time: number): boolean {
      return time >= presentationWindow.start && time <= presentationWindow.end;
    },
  };
}

// ── Diagnostic types ──────────────────────────────────────────
type RendererPath = "live" | "cached";
type SourceType = "DOM" | "OFFSCREEN" | "BLACK" | "NONE";
type MotionState = "ADVANCING" | "STALLED" | "FROZEN";
type SyncState = "ON_TIME" | "LATE" | "AHEAD";

interface SourceStats {
  domSelections: number;
  offscreenSelections: number;
  nullSelections: number;
  advancingFrames: number;
  stalledFrames: number;
  frozenFrames: number;
  onTimeFrames: number;
  lateFrames: number;
  aheadFrames: number;
  firstStalledFrame: number | null;
  firstFrozenFrame: number | null;
  firstOffscreenFrame: number | null;
}

const EMPTY_SOURCE_STATS = Object.freeze({
  domSelections: 0,
  offscreenSelections: 0,
  nullSelections: 0,
  advancingFrames: 0,
  stalledFrames: 0,
  frozenFrames: 0,
  onTimeFrames: 0,
  lateFrames: 0,
  aheadFrames: 0,
  firstStalledFrame: null,
  firstFrozenFrame: null,
  firstOffscreenFrame: null,
});

function createEmptySourceStats(): SourceStats {
  return { ...EMPTY_SOURCE_STATS };
}

export interface WebGLTransitionCompositorProps {
  timeMs: number;
  rendererPath: RendererPath;
  onFirstFrame?: () => void;
  /** The specific transition this compositor renders (resolved by the caller). */
  transitionId: string;
  placement: TransitionPlacement;
  outgoingSource: TransitionSource;
  incomingSource: TransitionSource;
  /**
   * When true, the compositor holds progress=1 (full B) past overlapEnd
   * until DOM B's frame matches the authoritative boundary source time
   * within one frame.  The compositor calls onBoundaryFrameReady() once
   * the match is confirmed.  The canvas is NOT cleared until composition
   * signals the reveal is complete.
   */
  holdAtEnd?: boolean;
  /** Fired once when DOM B's frame matches the boundary source time. */
  onBoundaryFrameReady?: () => void;
}

export const WebGLTransitionCompositor: React.FC<WebGLTransitionCompositorProps> = ({
  timeMs,
  rendererPath,
  onFirstFrame,
  transitionId,
  placement,
  outgoingSource,
  incomingSource,
  holdAtEnd = false,
  onBoundaryFrameReady,
}) => {
  const transitions = useEngineSelector(selectTransitions);
  const clips = useEngineSelector(selectAllClips);
  const canvasSize = useEngineSelector(selectCanvasSize);
  const fps = useEngineSelector(selectFps);

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const engineRef = useRef<TransitionEngine | null>(null);
  const engineReadyRef = useRef(false);
  const rafRef = useRef<number>(0);
  const timeMsRef = useRef(timeMs);
  timeMsRef.current = timeMs;
  const hasRenderedRef = useRef(false);
  const firstFrameFiredRef = useRef(false);
  const onFirstFrameRef = useRef(onFirstFrame);
  onFirstFrameRef.current = onFirstFrame;

  // Phase-3 instrumentation refs (no behavior change): one-shot markers for
  // the ACTIVATE → RENDER → TEXTURE_*_FIRST_RENDER → FIRST_VALID_COMPOSITE →
  // onFirstFrame(compositorReady) chain.
  const texARenderedRef = useRef(false);
  const texBRenderedRef = useRef(false);
  const firstValidCompositeRef = useRef(false);
  const firstSourceResolvedRef = useRef(false);

  // Boundary hold refs — keep compositor mounted past overlapEnd until DOM B
  // frame matches the authoritative boundary source time.
  const holdAtEndRef = useRef(holdAtEnd);
  holdAtEndRef.current = holdAtEnd;
  const onBoundaryFrameReadyRef = useRef(onBoundaryFrameReady);
  onBoundaryFrameReadyRef.current = onBoundaryFrameReady;
  const boundaryFiredRef = useRef(false);
  const holdStartRef = useRef(-1);

  // Renderer path tracking
  const rendererPathRef = useRef<RendererPath>(rendererPath);
  rendererPathRef.current = rendererPath;
  const prevRendererPathRef = useRef<RendererPath>(rendererPath);

  // UNGATED lifecycle marker — component instantiated, i.e. the playhead is
  // currently inside a transition overlap (this component mounts only then).
  // Distinct from MODULE-LOADED: prove the overlap was actually entered.
  useEffect(() => {
    // Reset identity tracking for THIS transition so bMountCount starts at 1.
    resetDomBTracking();
    if (isTransitionDebugEnabled()) {
      console.log("[Transition:DEBUG] COMPOSITOR_MOUNT", {
        transitionId,
        placement,
        timeMs: Number(timeMsRef.current.toFixed(1)),
      });
    }
    // Phase-3: reset stale latency telemetry for this transition.
    handoffTelemetry.sourcesReady = false;
    handoffTelemetry.outSourceType = "NONE";
    handoffTelemetry.inSourceType = "NONE";
    handoffTelemetry.smHasRenderedFirstFrame = null;
    handoffTelemetry.outRenderCount = 0;
    handoffTelemetry.inRenderCount = 0;
    handoffTelemetry.lastRenderResult = "n/a";
    handoffTelemetry.firstFrameReason = "n/a";
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Off-screen video elements
  const offscreenVideoARef = useRef<HTMLVideoElement | null>(null);
  const offscreenVideoBRef = useRef<HTMLVideoElement | null>(null);
  const videosReadyRef = useRef(false);

  // Texture state machine for offscreen video readiness (fixes fire-and-forget seek bug)
  const textureSmRef = useRef<TextureStateMachine & {
    onLoaded: (which: "outgoing" | "incoming") => void;
    seekTo: (which: "outgoing" | "incoming", targetTimeSec: number, video: HTMLVideoElement) => boolean;
    onSeeked: (which: "outgoing" | "incoming", video: HTMLVideoElement) => void;
    onRendered: (which: "outgoing" | "incoming") => void;
    reset: () => void;
    snapshot: () => TextureStateMachine;
  } | null>(null);

  // Cache DOM element references (avoid querySelector every frame)
  const cachedDomARef = useRef<{ id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null>(null);
  const cachedDomBRef = useRef<{ id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null>(null);

  // Solid-black canvas used as the incoming source for edge (IN/OUT) transitions.
  const blackCanvasBRef = useRef<HTMLCanvasElement | null>(null);

  // ── Diagnostic tracking refs ──
  const DIAG_EPSILON = 0.001;
  const DIAG_STALL_THRESHOLD = 5;
  const prevOutgoingTimeRef = useRef<number>(-1);
  const prevIncomingTimeRef = useRef<number>(-1);
  const prevTimelineTimeRef = useRef<number>(-1);
  const outStallCountRef = useRef(0);
  const inStallCountRef = useRef(0);
  const outCacheHitCountRef = useRef(0);
  const inCacheHitCountRef = useRef(0);
  const diagnosticFrameCountRef = useRef(0);
  const lastDiagnosticOutputRef = useRef<string>("");
  const maxDriftRef = useRef(0);

  // Separate stats for outgoing and incoming
  const outgoingStatsRef = useRef<SourceStats>(createEmptySourceStats());
  const incomingStatsRef = useRef<SourceStats>(createEmptySourceStats());

  const rendererSwitchesRef = useRef(0);
  const rendererSwitchFrameRef = useRef(0);
  const rendererSwitchTimeRef = useRef(0);

  // Source type and object tracking
  const prevOutSourceTypeRef = useRef<SourceType>("NONE");
  const prevInSourceTypeRef = useRef<SourceType>("NONE");
  const prevSourceARef = useRef<HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null>(null);
  const prevSourceBRef = useRef<HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null>(null);

  // Object identity tracking - session lifetime (never reset)
  const objectIdMapRef = useRef(new WeakMap<object, number>());
  const nextObjectIdRef = useRef(1);

  // ── END boundary probe ──
  // Captures source/lag state near overlapEnd to diagnose the END pop.
  type ProbeBranch = "RENDERING" | "GRACE_HOLD" | "EXITED";
  interface BoundaryProbe {
    timeMs: number;
    progress: number;
    probeDelta: number; // timeMs - overlapEnd
    overlapEnd: number;
    branch: ProbeBranch;
    outSourceType: SourceType;
    inSourceType: SourceType;
    outMotionState: string;
    inMotionState: string;
    outSyncState: string;
    inSyncState: string;
    outDriftMs: number;
    inDriftMs: number;
    outCurrentTime: number;
    inCurrentTime: number;
    outExpectedTime: number;
    inExpectedTime: number;
    hasRendered: boolean;
    firstFrameFired: boolean;
    outVideoReadyState: number;
    inVideoReadyState: number;
    pixelHash?: number; // hash of downsampled canvas pixel data
  }
  const boundaryProbesRef = useRef<BoundaryProbe[]>([]);
  const boundaryProbeTimeRef = useRef(0);
  const boundaryWindowEntryCountRef = useRef(0);

  // Fast integer hash of ImageData RGBA buffer (djb2 variant).
  // Used to detect pixel-level changes between boundary frames without
  // storing large pixel arrays.
  const hashImageData = (imgData: ImageData): number => {
    const d = imgData.data;
    let h = 5381;
    // Sample every 16th byte for speed (~1400 ops vs ~57K)
    for (let i = 0; i < d.length; i += 16) {
      h = ((h << 5) + h + d[i]) | 0;
    }
    return h;
  };

  // Two temp canvases for baking CSS filters/transforms — one per clip.
  // CSS filters on the container div (brightness/contrast/saturation) and
  // transforms (scale/rotate/position) are invisible to texImage2D — we must
  // render the source element through a 2D canvas with ctx.filter to bake them.
  // IMPORTANT: need two canvases because both clips are baked in the same frame
  // and their textures are uploaded sequentially — sharing one canvas would
  // overwrite clip A's result before it gets uploaded.
  const bakeCanvasARef = useRef<HTMLCanvasElement | null>(null);
  const bakeCtxARef = useRef<CanvasRenderingContext2D | null>(null);
  const bakeCanvasBRef = useRef<HTMLCanvasElement | null>(null);
  const bakeCtxBRef = useRef<CanvasRenderingContext2D | null>(null);

  const bakeSourceFrame = useCallback((
    source: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement,
    clipId: string,
    outputWidth: number,
    outputHeight: number,
    isOutgoing: boolean,
  ): HTMLCanvasElement | HTMLVideoElement | HTMLImageElement => {
    const { cssFilter, cssTransform, cssTransformOrigin } = getClipContainerStyles(clipId);

    // If no CSS effects, return source directly (fast path)
    if (!cssFilter && !cssTransform) return source;

    // Use separate canvas per clip to avoid overwrite
    const canvasRef = isOutgoing ? bakeCanvasARef : bakeCanvasBRef;
    const ctxRef = isOutgoing ? bakeCtxARef : bakeCtxBRef;

    if (!canvasRef.current) {
      canvasRef.current = document.createElement("canvas");
      ctxRef.current = canvasRef.current.getContext("2d");
    }
    const canvas = canvasRef.current;
    const ctx = ctxRef.current;
    if (!ctx) return source;

    canvas.width = outputWidth;
    canvas.height = outputHeight;
    ctx.clearRect(0, 0, outputWidth, outputHeight);

    ctx.save();

    // Apply CSS filter (brightness, contrast, saturate, etc.)
    if (cssFilter) {
      ctx.filter = cssFilter;
    }

    // Apply CSS transform (scale, rotate, translate).
    // IMPORTANT: getComputedStyle().transform returns the raw transform matrix,
    // but does NOT include the transform-origin offset. The browser internally
    // applies: translate(origin) * transform * translate(-origin).
    // We must replicate this on the canvas.
    if (cssTransform && cssTransform !== "none") {
      // Parse transform-origin (e.g. "50% 50%", "960px 540px", "center center")
      let originX = outputWidth / 2;
      let originY = outputHeight / 2;
      if (cssTransformOrigin) {
        const parts = cssTransformOrigin.split(/\s+/);
        if (parts.length >= 2) {
          const parseOrigin = (val: string, size: number): number => {
            if (val.endsWith("%")) return size * parseFloat(val) / 100;
            if (val.endsWith("px")) return parseFloat(val);
            if (val === "center") return size / 2;
            if (val === "left" || val === "top") return 0;
            if (val === "right" || val === "bottom") return size;
            return parseFloat(val) || size / 2;
          };
          originX = parseOrigin(parts[0], outputWidth);
          originY = parseOrigin(parts[1], outputHeight);
        }
      }

      // translate(origin) * transform * translate(-origin)
      ctx.translate(originX, originY);

      const matrixMatch = cssTransform.match(/matrix\(([^)]+)\)/);
      if (matrixMatch) {
        const values = matrixMatch[1].split(",").map(v => parseFloat(v.trim()));
        if (values.length === 6) {
          ctx.transform(values[0], values[1], values[2], values[3], values[4], values[5]);
        }
      } else {
        const m3dMatch = cssTransform.match(/matrix3d\(([^)]+)\)/);
        if (m3dMatch) {
          const v = m3dMatch[1].split(",").map(x => parseFloat(x.trim()));
          ctx.transform(v[0], v[1], v[4], v[5], v[12], v[13]);
        }
      }

      ctx.translate(-originX, -originY);
    }

    ctx.drawImage(source, 0, 0, outputWidth, outputHeight);
    ctx.restore();

    return canvas;
  }, []);

  // Resolve the specific transition by ID plus its explicit sources, then build
  // the overlap. No scanning for "first active" — the caller decides which
  // transitions are active and passes them down.
  const activeTransition = useMemo(() => {
    const transition = transitions.find((t) => t.id === transitionId);
    if (!transition) return null;
    if (!REGISTERED_TRANSITION_KINDS.includes(transition.kind)) return null;

    if (outgoingSource.type !== "clip") return null;
    const outgoing = outgoingSource.clip;

    const incoming: (TransitionSource & { type: "clip" }) | null =
      incomingSource.type === "clip" ? { type: "clip", clip: incomingSource.clip } : null;

    const overlap = buildTransitionOverlap(
      placement,
      transition,
      { type: "clip", clip: outgoing as any },
      incoming,
    );
    if (!overlap) return null;

    // Build the AUTHORITATIVE adjusted clips using the canonical builders.
    // Both the WebGL compositor and DOM renderer MUST use these adjusted
    // clips for source-time computation — this is the single source of truth.
    const incomingClip = incoming?.clip ?? null;
    const adjustedOutgoing = buildAdjustedOutgoing(outgoing as any, overlap);
    const adjustedIncoming = incomingClip
      ? buildAdjustedIncoming(incomingClip as any, overlap)
      : null;

    return {
      transition,
      outgoing,
      incoming: incomingClip,
      overlap,
      adjustedOutgoing,
      adjustedIncoming,
    };
  }, [transitionId, placement, outgoingSource, incomingSource, transitions]);

  // Create/destroy off-screen video elements only when the transition ID changes
  // (not when duration/params change — that would cause a playback freeze)
  const activeTransitionIdRef = useRef<string | null>(null);
  const currentId = activeTransition?.transition?.id ?? null;

  useEffect(() => {
    // Skip if same transition — only recreate when the actual transition changes
    if (currentId === activeTransitionIdRef.current) return;
    activeTransitionIdRef.current = currentId;

    videosReadyRef.current = false;
    cachedDomARef.current = null;
    cachedDomBRef.current = null;
    blackCanvasBRef.current = null;
    firstFrameFiredRef.current = false;
    boundaryFiredRef.current = false;
    holdStartRef.current = -1;

    if (!activeTransition) {
      if (offscreenVideoARef.current) {
        offscreenVideoARef.current.pause();
        offscreenVideoARef.current.src = "";
        offscreenVideoARef.current = null;
      }
      if (offscreenVideoBRef.current) {
        offscreenVideoBRef.current.pause();
        offscreenVideoBRef.current.src = "";
        offscreenVideoBRef.current = null;
      }
      textureSmRef.current = null;
      return;
    }

    // PROBE-MOUNTED: one-time log when a WebGL BETWEEN transition mounts.
    // Proves the compositor mounts and reveals the overlap window so the
    // ENDProbe window (±100ms around overlapEnd) can be correlated with
    // the mount timing.
    const _probeOverlap = activeTransition.overlap.presentationWindow;
    if (placement === "BETWEEN" && isTransitionDebugEnabled()) {
      console.log(`[Transition:PROBE-MOUNTED] ${activeTransition.transition.id}`, {
        transitionId: activeTransition.transition.id,
        kind: activeTransition.transition.kind,
        overlapStart: _probeOverlap.start,
        overlapEnd: _probeOverlap.end,
        timeMs: timeMsRef.current,
      });
    }

    const { transition } = activeTransition;
    const srcA = getClipSrc(transition.outgoingClipId, clips);
    const srcB = incomingSource.type === "clip" ? getClipSrc(incomingSource.clip.id, clips) : null;

    // Create texture state machine for this transition
    const sm = createTextureStateMachine({ fps });
    textureSmRef.current = sm as typeof textureSmRef.current;

    let readyA = !srcA;
    let readyB = !srcB;

    const checkReady = () => {
      if (readyA && readyB) {
        videosReadyRef.current = true;
      }
    };
    // Sources with no offscreen video (image clips, black edge source) are
    // ready immediately.
    checkReady();

    if (srcA) {
      const vidA = document.createElement("video");
      vidA.src = srcA;
      vidA.crossOrigin = "anonymous";
      vidA.muted = true;
      vidA.playsInline = true;
      vidA.preload = "auto";
      vidA.style.position = "absolute";
      vidA.style.left = "-9999px";
      vidA.style.width = "1px";
      vidA.style.height = "1px";
      vidA.addEventListener("loadeddata", () => {
        dbg("webgl", `Offscreen video A: loadeddata`, {
          clipId: transition.outgoingClipId,
          videoWidth: vidA.videoWidth,
          videoHeight: vidA.videoHeight,
          duration: vidA.duration,
        });
        sm.onLoaded("outgoing");
        readyA = true; checkReady();
      }, { once: true });
      vidA.addEventListener("seeked", () => {
        sm.onSeeked("outgoing", vidA);
      });
      document.body.appendChild(vidA);
      offscreenVideoARef.current = vidA;
    }

    if (srcB) {
      const vidB = document.createElement("video");
      vidB.src = srcB;
      vidB.crossOrigin = "anonymous";
      vidB.muted = true;
      vidB.playsInline = true;
      vidB.preload = "auto";
      vidB.style.position = "absolute";
      vidB.style.left = "-9999px";
      vidB.style.width = "1px";
      vidB.style.height = "1px";
      vidB.addEventListener("loadeddata", () => {
        dbg("webgl", `Offscreen video B: loadeddata`, {
          clipId: transition.incomingClipId,
          videoWidth: vidB.videoWidth,
          videoHeight: vidB.videoHeight,
          duration: vidB.duration,
        });
        sm.onLoaded("incoming");
        readyB = true; checkReady();
      }, { once: true });
      vidB.addEventListener("seeked", () => {
        sm.onSeeked("incoming", vidB);
      });
      document.body.appendChild(vidB);
      offscreenVideoBRef.current = vidB;
    }

    return () => {
      videosReadyRef.current = false;
      textureSmRef.current = null;
      blackCanvasBRef.current = null;
      if (offscreenVideoARef.current) {
        offscreenVideoARef.current.pause();
        offscreenVideoARef.current.src = "";
        offscreenVideoARef.current.remove();
        offscreenVideoARef.current = null;
      }
      if (offscreenVideoBRef.current) {
        offscreenVideoBRef.current.pause();
        offscreenVideoBRef.current.src = "";
        offscreenVideoBRef.current.remove();
        offscreenVideoBRef.current = null;
      }
    };
  }, [activeTransition?.transition?.id]);

  // Lazy-init WebGL engine
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !activeTransition) return;

    let disposed = false;
    engineReadyRef.current = false;
    const engine = createTransitionEngine();

    dbg("webgl", `Compositor: INIT WebGL engine`, {
      transitionId: activeTransition.transition.id,
      transitionKind: activeTransition.transition.kind,
      overlapStart: activeTransition.overlap.presentationWindow.start.toFixed(1),
      overlapEnd: activeTransition.overlap.presentationWindow.end.toFixed(1),
    });

    (async () => {
      const ok = await engine.initialize(canvas);
      if (ok && !disposed) {
        engineRef.current = engine;
        engineReadyRef.current = true;
        dbg("webgl", `Compositor: WebGL engine READY`, {
          transitionId: activeTransition.transition.id,
        });
      } else {
        if (!ok) console.warn("[Compositor] WebGL2 init failed");
        engine.destroy();
        dbg("webgl", `Compositor: WebGL engine INIT FAILED`, {
          ok,
        });
      }
    })();

    return () => {
      disposed = true;
      engineReadyRef.current = false;
      untrackRaf(rafRef.current);
      cancelAnimationFrame(rafRef.current);
      engine.destroy();
      engineRef.current = null;
      hasRenderedRef.current = false;
      dbg("webgl", `Compositor: WebGL engine DESTROYED`);
    };
  }, [!!activeTransition]);

  // Stable refs for renderFrame
  const activeTransitionRef = useRef(activeTransition);
  activeTransitionRef.current = activeTransition;
  const canvasSizeRef = useRef(canvasSize);
  canvasSizeRef.current = canvasSize;
  const fpsRef = useRef(fps);
  fpsRef.current = fps;

  // Compute source time for a clip at a given timeMs.
  const computeSourceTime = useCallback((
    clip: { display: { from: number }; trim: { from: number; to: number }; details: Record<string, unknown> },
    timeMs: number,
  ): number => {
    const trimFrom = (clip.trim?.from ?? 0) / 1000;
    const trimTo = (clip.trim?.to ?? 0) / 1000;
    const playbackRate = Math.max(0.0625, (clip.details?.playbackRate as number) || 1);
    const elapsed = (timeMs - clip.display.from) / 1000;
    const sourceTime = trimFrom + elapsed * playbackRate;
    return Math.max(trimFrom, Math.min(sourceTime, trimTo > 0 ? trimTo : Infinity));
  }, []);

  // Get stable object identity for diagnostic logging (session lifetime)
  const getObjectId = useCallback((el: object): string => {
    const map = objectIdMapRef.current;
    if (!map.has(el)) {
      map.set(el, nextObjectIdRef.current++);
    }
    const id = map.get(el)!;
    const typeName = el instanceof HTMLVideoElement ? "video"
      : el instanceof HTMLCanvasElement ? "canvas"
      : el instanceof HTMLImageElement ? "img"
      : "element";
    return `${typeName}#${id}`;
  }, []);

  // Clear the compositor canvas
  const clearCanvas = useCallback(() => {
    const engine = engineRef.current;
    if (!engine) return;
    const gl = engine.getGL();
    if (!gl) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
  }, []);

  // Render loop
  const renderFrame = useCallback(() => {
    const frameEnd = rafMonitor.startFrame("transition", DiagLevel.FULL, 33);
    const engine = engineRef.current;
    const canvas = canvasRef.current;
    const at = activeTransitionRef.current;
    const size = canvasSizeRef.current;
    if (!engine || !canvas || !at || !size) {
      // at may still be valid here (engine/canvas/size not ready yet) — log
      // the boundary window if we can compute it.
      if (at) {
        const _end = at.overlap.presentationWindow.end;
        const _delta = timeMsRef.current - _end;
        if (_delta >= -100 && _delta <= 100 && isTransitionDebugEnabled()) {
          boundaryWindowEntryCountRef.current++;
          console.log(`[Transition:BOUNDARY-WINDOW] ${at.transition.id}`, {
            reason: "no-engine/canvas/size",
            entry: boundaryWindowEntryCountRef.current,
            timeMs: timeMsRef.current.toFixed(1),
            overlapEnd: _end.toFixed(1),
            deltaMs: _delta.toFixed(1),
            sourcesReady: videosReadyRef.current,
            hasRendered: hasRenderedRef.current,
          });
        }
      }
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }

    const gl = engine.getGL();

    const TIMING = isTransitionDebugEnabled();
    const overlapStart = at.overlap.presentationWindow.start;
    const overlapEnd = at.overlap.presentationWindow.end;
    const GRACE_MS = 100;
    const PROBE_WINDOW_MS = 100;
    const outsideWindow = timeMsRef.current < overlapStart || timeMsRef.current > overlapEnd + GRACE_MS;
    const sourcesReady = videosReadyRef.current;
    // Phase-3: publish the gate state every frame (incl. early-return paths).
    handoffTelemetry.sourcesReady = sourcesReady;

    // Unconditional boundary-window logger. Fires at every renderFrame
    // early return when the playhead is within ±100ms of overlapEnd, so we
    // can prove whether renderFrame is entering the window at all and which
    // early return (if any) suppresses the ENDProbe.
    const logBoundaryWindow = (reason: string) => {
      if (!isTransitionDebugEnabled()) return;
      const delta = timeMsRef.current - overlapEnd;
      if (delta < -PROBE_WINDOW_MS || delta > PROBE_WINDOW_MS) return;
      boundaryWindowEntryCountRef.current++;
      console.log(`[Transition:BOUNDARY-WINDOW] ${at.transition.id}`, {
        reason,
        entry: boundaryWindowEntryCountRef.current,
        timeMs: timeMsRef.current.toFixed(1),
        overlapEnd: overlapEnd.toFixed(1),
        deltaMs: delta.toFixed(1),
        sourcesReady,
        hasRendered: hasRenderedRef.current,
      });
    };

    if (!gl) {
      logBoundaryWindow("no-gl");
      handoffTelemetry.lastRenderResult = "NO_GL";
      return;
    }

    // ── Early source resolves (needed by boundary hold check below) ──
    // Resolves DOM elements for clips A and B so the boundary hold block
    // can re-render progress=1 and read B's currentTime.  Full resolution
    // (seek logic, caching, offscreen fallback) happens later in
    // "Resolve Outgoing" / "Resolve Incoming".
    let elementA: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null = null;
    let elementB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null = null;
    let domB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null = null;
    if (at.outgoing) {
      const domA = cachedDomARef.current?.id === at.transition.outgoingClipId && cachedDomARef.current.el
        ? cachedDomARef.current.el
        : getClipSourceElement(at.transition.outgoingClipId, at.outgoing.type ?? "video");
      if (domA) elementA = domA;
    }
    if (at.incoming) {
      domB = cachedDomBRef.current?.id === at.transition.incomingClipId && cachedDomBRef.current.el
        ? cachedDomBRef.current.el
        : getClipSourceElement(at.transition.incomingClipId!, at.incoming.type ?? "video");
      if (domB) elementB = domB;
    }

    // ── Live-DOM-first readiness (staged fix) ──
    // The compositor prefers the already-loaded live DOM source elements
    // (resolved above via getClipSourceElement). The offscreen reloads
    // created in the mount effect remain a valid fallback, but their ~0.5s
    // load latency must NOT block rendering while the live DOM is ready.
    // If the live DOM sources are ready (or ready once remounted), mark the
    // compositor ready immediately; the mount effect still flips it true for
    // the pure-offscreen fallback path.
    {
      const aEl = elementA;
      const bEl = elementB;
      const aOk = !at.outgoing
        ? true
        : aEl instanceof HTMLVideoElement
          ? aEl.readyState >= 2
          : !!aEl;
      const bOk = !at.incoming
        ? true
        : bEl instanceof HTMLVideoElement
          ? bEl.readyState >= 2
          : !!bEl;
      if (aOk && bOk) videosReadyRef.current = true;
    }

    // ── Handoff Telemetry HUD (per-frame, console-free) ──
    // Publish the live boundary state. bElementId/bMountCount prove whether
    // the DOM B <video> was remounted (currentTime reset) at the handoff.
    if (at.incoming) {
      const _bndSrc = computeIncomingSourceTimeAt(at.incoming, at.overlap, overlapEnd);
      handoffTelemetry.boundarySourceMs = _bndSrc;
      const _domBCur = domB instanceof HTMLVideoElement ? domB.currentTime * 1000 : null;
      handoffTelemetry.domBCurrentTimeMs = _domBCur;
      handoffTelemetry.deltaMs = _domBCur != null ? _domBCur - _bndSrc : null;
      noteDomBElement(domB ?? null);
    }

    // ── Boundary Hold: keep compositor mounted past overlapEnd ──
    // When holdAtEnd is true, the compositor renders progress=1 (full B)
    // hold frames and waits for DOM B's video currentTime to match the
    // authoritative boundary source time within one frame.  The canvas
    // is NOT cleared until composition.tsx confirms the reveal.
    if (hasRenderedRef.current && timeMsRef.current > overlapEnd && holdAtEndRef.current && at.incoming) {
      // Record when the hold started (first frame past overlapEnd)
      if (holdStartRef.current < 0) holdStartRef.current = timeMsRef.current;

      const holdElapsedMs = timeMsRef.current - holdStartRef.current;
      const frameDurationMs = frameMs(fpsRef.current ?? 30);

      // Compute the AUTHORITATIVE boundary source time for clip B.
      // This is the exact source frame the compositor showed at progress=1.
      const boundarySourceMs = computeIncomingSourceTimeAt(
        at.incoming, at.overlap, overlapEnd,
      );

      // Check DOM B's actual video currentTime against the authoritative
      // boundary source time.  Also acceptable: offscreen B seek settled.
      let domBReady = false;
      if (domB instanceof HTMLVideoElement) {
        const domBTimeMs = domB.currentTime * 1000;
        domBReady = !domB.seeking
          && domB.readyState >= 2
          && sourceTimesWithinOneFrame(domBTimeMs, boundarySourceMs, fpsRef.current ?? 30);
      } else if (domB) {
        // DOM B is a canvas/image element — cannot read currentTime;
        // treat as ready if element exists and compositor has rendered.
        domBReady = true;
      }

      handoffTelemetry.domBReady = domBReady;

      if (domBReady && !boundaryFiredRef.current) {
        // ── Handoff measurement (no behavior change) ──
        // Capture the three source times so we can classify the exit jump:
        //   boundarySourceMs = authoritative B frame at overlapEnd
        //   webglBSourceMs   = B frame actually held in the texture now
        //   domBSourceMs     = DOM B frame at reveal
        const webglBSourceMs = computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMsRef.current);
        const domBSourceMs = domB instanceof HTMLVideoElement ? domB.currentTime * 1000 : null;
        dbg("webgl", `[Transition:HandoffMeasure] ${at.transition.id}`, {
          boundarySourceMs: boundarySourceMs.toFixed(2),
          webglBSourceMs: webglBSourceMs.toFixed(2),
          domBSourceMs: domBSourceMs != null ? domBSourceMs.toFixed(2) : "n/a",
          deltaWebglBoundary: (webglBSourceMs - boundarySourceMs).toFixed(2),
          deltaDomBoundary: domBSourceMs != null ? (domBSourceMs - boundarySourceMs).toFixed(2) : "n/a",
          deltaWebglDom: domBSourceMs != null ? (webglBSourceMs - domBSourceMs).toFixed(2) : "n/a",
          holdElapsedMs: holdElapsedMs.toFixed(1),
        });

        // DOM B is on the same source frame → safe to reveal.
        boundaryFiredRef.current = true;
        handoffTelemetry.boundaryFired = true;
        if (isTransitionDebugEnabled()) {
          console.log("[Transition:DEBUG] BOUNDARY_FIRED", {
            transitionId: at.transition.id,
            boundarySourceMs: Number(boundarySourceMs.toFixed(1)),
            holdElapsedMs: Number(holdElapsedMs.toFixed(1)),
            domBReady,
          });
        }
        dbg("webgl", `Compositor: BOUNDARY READY — DOM B matches authoritative frame`, {
          boundarySourceMs: boundarySourceMs.toFixed(1),
          holdElapsedMs: holdElapsedMs.toFixed(1),
        });
        onBoundaryFrameReadyRef.current?.();

        // Do NOT clear the canvas here. composition.tsx reveals DOM B on the
        // next React commit; clearing first exposed a transparent canvas for
        // 1+ frames while B was still at opacity 0 — the few-ms black flash
        // at transition exit. The canvas keeps showing the last full-B frame
        // until composition hides/unmounts it (exit path below clears).
        holdStartRef.current = -1;
        rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
        return;
      }

      // Not ready yet — hold the last frame (progress=1, full B).
      // Diagnostic: surface WHY the hold never completes (e.g. B's media
      // failed to decode → domB.currentTime never reaches boundarySourceMs).
      // This is the usual cause of a missing [Transition:HandoffMeasure]:
      // an unsupported-codec clip (Code 4) never becomes ready, so the
      // boundary gate can't fire and the reveal falls through to the
      // 4000ms safety cap (or stays black).
      const domBErr =
        domB instanceof HTMLVideoElement && domB.error ? domB.error.code : null;
      dbgThrottled("webgl", "BoundaryHold pending — B not ready", {
        transitionId: at.transition.id,
        hasDomB: !!domB,
        domBIsVideo: domB instanceof HTMLVideoElement,
        domBReady,
        domBTimeMs: domB instanceof HTMLVideoElement ? (domB.currentTime * 1000).toFixed(1) : "n/a",
        domBReadyState: domB instanceof HTMLVideoElement ? domB.readyState : "n/a",
        domBError: domBErr,
        boundarySourceMs: boundarySourceMs.toFixed(1),
        holdElapsedMs: holdElapsedMs.toFixed(1),
      });

      // Render a single progress=1 frame to keep the canvas opaque.
      // elementA/elementB may not be resolved yet (they're resolved later
      // in "Resolve Incoming") — skip re-render if unavailable; the canvas
      // already shows the last valid progress=1 frame from the overlap.
      if (at.overlap.renderWindow.status !== "unrenderable" && elementA && elementB) {
        const bakeA = bakeSourceFrame(elementA, at.transition.outgoingClipId, size.width, size.height, true);
        const bakeB = bakeSourceFrame(elementB, at.incoming?.id ?? "", size.width, size.height, false);
        const texA = engine.uploadToSlot("A", bakeA);
        const texB = engine.uploadToSlot("B", bakeB);
        if (texA && texB) {
          const renderSize = { width: size.width, height: size.height, frameRate: fpsRef.current ?? 30 };
          // MUST blit the shader-composited output — NOT texB directly.
          // Source textures are uploaded with UNPACK_FLIP_Y_WEBGL=true; only
          // the FBO round-trip through execute() compensates that flip.
          // Blitting texB raw displayed clip B UPSIDE DOWN whenever this
          // boundary-hold frame rendered (the random flip bug).
          const holdOutputTex = engine.execute(
            at.transition.kind, texA, texB, 1.0, renderSize,
            at.transition.easing ?? "linear",
            // Typed project bag → shader uniforms (colors → R/G/B,
            // toggles → 0/1, selects → option index). Never pass the raw
            // bag: a colour string would reach uniform1f as NaN.
            encodeTransitionParams(getTransitionDef(at.transition.kind), at.transition.params),
          );
          if (holdOutputTex) engine.blitToCanvas(holdOutputTex, renderSize);
        }
      }

      // Safety fallback after 3s — never expose mismatched DOM B.
      // Keep the compositor's valid full-B frame frozen; log the stall.
      if (holdElapsedMs > 3000) {
        if (!boundaryFiredRef.current) {
          console.warn(
            `[Transition:BOUNDARY-STALL] ${at.transition.id}`,
            `DOM B not synchronized after 3s — keeping valid B frame frozen.`,
            `boundarySourceMs=${boundarySourceMs.toFixed(1)}`,
            `holdElapsedMs=${holdElapsedMs.toFixed(1)}`,
          );
        }
        // Do NOT reveal DOM B, do NOT clear canvas — keep compositor visible.
        // Recovery is handled by composition.tsx when the playhead leaves the
        // transition (inWebGLOverlap flips false, compositor unmounts naturally).
        rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
        return;
      }

      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }

    // Exit: clear canvas and end trace
    if (outsideWindow && sourcesReady) {
      logBoundaryWindow("exit");
      if (hasRenderedRef.current) {
        dbg("webgl", `Compositor: EXITING overlap — clearing canvas`, {
          timeMs: timeMsRef.current.toFixed(1),
          overlapEnd: overlapEnd.toFixed(1),
        });
        transitionDebug.endTransition(at.transition.id);
        logResourceSnapshot(captureResourceSnapshot("transition-end"));

        // Print performance summary
        if (isTransitionDebugEnabled()) {
          const budget = new FrameBudgetDetector({ fps: fpsRef.current ?? 30, multiplier: 2.0 });
          const overBudgetCount = transitionPerfStats.getStats().resolveInSeek?.values.filter(v => v > budget.budgetMs).length ?? 0;
          transitionPerfStats.printSummary(overBudgetCount, fpsRef.current ?? 30);
          transitionPerfStats.reset();
        }

        // Print diagnostic summary with measured facts
        if (TIMING && diagnosticFrameCountRef.current > 0) {
          const totalFrames = diagnosticFrameCountRef.current;
          const outCacheHitPercent = totalFrames > 0 ? (outCacheHitCountRef.current / totalFrames) * 100 : 0;
          const inCacheHitPercent = totalFrames > 0 ? (inCacheHitCountRef.current / totalFrames) * 100 : 0;
          
          console.log(`═══════════════════════════════════════`);
          console.log(`Transition Diagnostic Summary`);
          console.log(`  Transition: ${at.transition.id}`);
          console.log(`  Clip A: ${at.transition.outgoingClipId}`);
          console.log(`  Clip B: ${at.transition.incomingClipId ?? "unknown"}`);
          console.log(``);
          console.log(`  Outgoing Source Selection:`);
          console.log(`    DOM frames: ${outgoingStatsRef.current.domSelections} / ${totalFrames}`);
          console.log(`    Offscreen frames: ${outgoingStatsRef.current.offscreenSelections} / ${totalFrames}`);
          console.log(`    Null frames: ${outgoingStatsRef.current.nullSelections} / ${totalFrames}`);
          console.log(`  Incoming Source Selection:`);
          console.log(`    DOM frames: ${incomingStatsRef.current.domSelections} / ${totalFrames}`);
          console.log(`    Offscreen frames: ${incomingStatsRef.current.offscreenSelections} / ${totalFrames}`);
          console.log(`    Null frames: ${incomingStatsRef.current.nullSelections} / ${totalFrames}`);
          console.log(``);
          console.log(`  Outgoing Source State:`);
          console.log(`    ADVANCING frames: ${outgoingStatsRef.current.advancingFrames} / ${totalFrames}`);
          console.log(`    STALLED frames: ${outgoingStatsRef.current.stalledFrames} / ${totalFrames}`);
          console.log(`    FROZEN frames: ${outgoingStatsRef.current.frozenFrames} / ${totalFrames}`);
          console.log(`  Incoming Source State:`);
          console.log(`    ADVANCING frames: ${incomingStatsRef.current.advancingFrames} / ${totalFrames}`);
          console.log(`    STALLED frames: ${incomingStatsRef.current.stalledFrames} / ${totalFrames}`);
          console.log(`    FROZEN frames: ${incomingStatsRef.current.frozenFrames} / ${totalFrames}`);
          console.log(``);
          console.log(`  Outgoing Sync State:`);
          console.log(`    ON_TIME frames: ${outgoingStatsRef.current.onTimeFrames} / ${totalFrames}`);
          console.log(`    LATE frames: ${outgoingStatsRef.current.lateFrames} / ${totalFrames}`);
          console.log(`    AHEAD frames: ${outgoingStatsRef.current.aheadFrames} / ${totalFrames}`);
          console.log(`  Incoming Sync State:`);
          console.log(`    ON_TIME frames: ${incomingStatsRef.current.onTimeFrames} / ${totalFrames}`);
          console.log(`    LATE frames: ${incomingStatsRef.current.lateFrames} / ${totalFrames}`);
          console.log(`    AHEAD frames: ${incomingStatsRef.current.aheadFrames} / ${totalFrames}`);
          console.log(``);
          console.log(`  First Occurrences:`);
          console.log(`    Outgoing STALLED: frame ${outgoingStatsRef.current.firstStalledFrame ?? "never"}`);
          console.log(`    Outgoing FROZEN: frame ${outgoingStatsRef.current.firstFrozenFrame ?? "never"}`);
          console.log(`    Outgoing OFFSCREEN: frame ${outgoingStatsRef.current.firstOffscreenFrame ?? "never"}`);
          console.log(`    Incoming STALLED: frame ${incomingStatsRef.current.firstStalledFrame ?? "never"}`);
          console.log(`    Incoming FROZEN: frame ${incomingStatsRef.current.firstFrozenFrame ?? "never"}`);
          console.log(`    Incoming OFFSCREEN: frame ${incomingStatsRef.current.firstOffscreenFrame ?? "never"}`);
          console.log(``);
          console.log(`  Cache Reuse:`);
          console.log(`    Outgoing cache hits: ${outCacheHitCountRef.current} / ${totalFrames} (${outCacheHitPercent.toFixed(0)}%)`);
          console.log(`    Incoming cache hits: ${inCacheHitCountRef.current} / ${totalFrames} (${inCacheHitPercent.toFixed(0)}%)`);
          console.log(``);
          console.log(`  Renderer:`);
          console.log(`    Switches: ${rendererSwitchesRef.current}`);
          if (rendererSwitchFrameRef.current > 0) {
            console.log(`    Switched at frame: ${rendererSwitchFrameRef.current}`);
            console.log(`    Timeline at switch: ${rendererSwitchTimeRef.current.toFixed(3)}s`);
          }
          console.log(`    Final path: ${rendererPathRef.current}`);
          console.log(``);
          console.log(`  Drift:`);
          console.log(`    Maximum: ${maxDriftRef.current.toFixed(0)}ms`);
          console.log(`═══════════════════════════════════════`);
        }
        
        // Reset diagnostic refs for next transition using factory function
        diagnosticFrameCountRef.current = 0;
        outCacheHitCountRef.current = 0;
        inCacheHitCountRef.current = 0;
        maxDriftRef.current = 0;
        outgoingStatsRef.current = createEmptySourceStats();
        incomingStatsRef.current = createEmptySourceStats();
        rendererSwitchesRef.current = 0;
        rendererSwitchFrameRef.current = 0;
        rendererSwitchTimeRef.current = 0;
        
        // NOTE: Don't reset objectIdMapRef - session lifetime

        clearCanvas();
        hasRenderedRef.current = false;
        firstFrameFiredRef.current = false;
        texARenderedRef.current = false;
        texBRenderedRef.current = false;
        firstValidCompositeRef.current = false;
        firstSourceResolvedRef.current = false;
      }
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }

    // Past overlap end but within grace period — hold last frame
    if (timeMsRef.current > overlapEnd || !sourcesReady) {
      logBoundaryWindow("grace-hold");
      handoffTelemetry.lastRenderResult = "GRACE_HOLD";
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }

    // Don't render until off-screen videos have loaded data
    if (!videosReadyRef.current) {
      logBoundaryWindow("videos-not-ready");
      handoffTelemetry.lastRenderResult = "NO_SOURCE";
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }

    // Activation: create trace on first frame
    if (!hasRenderedRef.current) {
      hasRenderedRef.current = true;
      // UNGATED lifecycle marker — compositor rendered its first frame.
      console.log("[Transition:DEBUG] RENDER", {
        transitionId: at.transition.id,
        kind: at.transition.kind,
        timeMs: Number(timeMsRef.current.toFixed(1)),
        hasIncoming: !!at.incoming,
      });

      // Reset diagnostic refs
      prevOutgoingTimeRef.current = -1;
      prevIncomingTimeRef.current = -1;
      prevTimelineTimeRef.current = -1;
      outStallCountRef.current = 0;
      inStallCountRef.current = 0;
      outCacheHitCountRef.current = 0;
      inCacheHitCountRef.current = 0;
      diagnosticFrameCountRef.current = 0;
      lastDiagnosticOutputRef.current = "";
      maxDriftRef.current = 0;
      
      // Reset stats using factory function
      outgoingStatsRef.current = createEmptySourceStats();
      incomingStatsRef.current = createEmptySourceStats();
      
      rendererSwitchesRef.current = 0;
      rendererSwitchFrameRef.current = 0;
      rendererSwitchTimeRef.current = 0;
      prevRendererPathRef.current = rendererPathRef.current;
      prevSourceARef.current = null;
      prevSourceBRef.current = null;
      prevOutSourceTypeRef.current = "NONE";
      prevInSourceTypeRef.current = "NONE";
      
      // NOTE: Don't reset objectIdMapRef - session lifetime

      transitionDebug.startTransition(at.transition.id, {
        transitionId: at.transition.id,
        kind: at.transition.kind,
        clipA: at.transition.outgoingClipId,
        clipB: at.transition.incomingClipId ?? "unknown",
        timelineMs: { start: overlapStart, end: overlapEnd },
      });

      transitionDebug.recordEvent(at.transition.id, "activation", timeMsRef.current, {
        kind: at.transition.kind,
        overlapDurationMs: (overlapEnd - overlapStart).toFixed(0),
      });

      // Start performance stats tracking
      if (isTransitionDebugEnabled()) {
        transitionPerfStats.startTransition(at.transition.id, at.transition.kind);
      }

      logResourceSnapshot(captureResourceSnapshot("transition-start"));
      dbg("webgl", `Compositor: FIRST FRAME rendered`, {
        transitionKind: at.transition.kind,
        timeMs: timeMsRef.current.toFixed(1),
      });
      // NOTE: onFirstFrame is now gated behind textureSm.hasRenderedFirstFrame
      // to prevent hiding DOM clips before offscreen textures are confirmed ready.
    }

    const frameStart = performance.now();
    const trace = transitionDebug.currentTrace(at.transition.id);

    // ── Resolve Outgoing: Find Source ──
    const resolveOutFindStart = TIMING ? performance.now() : 0;
    // elementA resolved earlier (before boundary hold block) — reuse it here.
    let outSourceType: SourceType = "NONE";
    let expectedOutgoingTime: number | undefined;
    const domA = cachedDomARef.current?.id === at.transition.outgoingClipId && cachedDomARef.current.el
      ? cachedDomARef.current.el
      : getClipSourceElement(at.transition.outgoingClipId, at.outgoing.type ?? "video");
    if (domA) {
      cachedDomARef.current = { id: at.transition.outgoingClipId, el: domA };
      elementA = domA;
      outSourceType = "DOM";
    } else {
      cachedDomARef.current = null;
    }
    const resolveOutFindMs = TIMING ? performance.now() - resolveOutFindStart : 0;

    // ── Resolve Outgoing: Request Seek ──
    const resolveOutSeekStart = TIMING ? performance.now() : 0;
    const sm = textureSmRef.current;
    if (!elementA && offscreenVideoARef.current && offscreenVideoARef.current.readyState >= 2 && sm) {
      expectedOutgoingTime = computeSourceTime(at.outgoing, timeMsRef.current);
      const targetSec = expectedOutgoingTime;
      sm.seekTo("outgoing", targetSec, offscreenVideoARef.current);
      elementA = offscreenVideoARef.current;
      outSourceType = "OFFSCREEN";
    }
    const resolveOutSeekMs = TIMING ? performance.now() - resolveOutSeekStart : 0;

    // ── Resolve Incoming: Find Source ──
    const resolveInFindStart = TIMING ? performance.now() : 0;
    // elementB resolved earlier (before boundary hold block) — reuse it here.
    let inSourceType: SourceType = "NONE";
    let expectedIncomingTime: number | undefined;
    // domB is resolved earlier (before boundary hold block) — reuse it here.

    if (!at.incoming) {
      // Edge transition (IN/OUT): the incoming side is solid black — never a clip.
      if (!blackCanvasBRef.current) {
        const black = document.createElement("canvas");
        black.width = size.width;
        black.height = size.height;
        const ctx = black.getContext("2d");
        if (ctx) {
          ctx.fillStyle = "#000000";
          ctx.fillRect(0, 0, size.width, size.height);
        }
        blackCanvasBRef.current = black;
      }
      elementB = blackCanvasBRef.current;
      inSourceType = "BLACK";
      cachedDomBRef.current = null;
    } else {
      if (domB) {
        cachedDomBRef.current = { id: at.transition.incomingClipId!, el: domB };
        elementB = domB;
        inSourceType = "DOM";
      } else {
        cachedDomBRef.current = null;
      }
    }
    const resolveInFindMs = TIMING ? performance.now() - resolveInFindStart : 0;

    // ── Resolve Incoming: Request Seek ──
    // Use the AUTHORITATIVE adjusted mapping (computeIncomingSourceTimeAt)
    // so the offscreen seek target matches the DOM renderer's source frame.
    const resolveInSeekStart = TIMING ? performance.now() : 0;
    if (at.incoming && !elementB && offscreenVideoBRef.current && offscreenVideoBRef.current.readyState >= 2 && sm) {
      const authoritativeMs = computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMsRef.current);
      expectedIncomingTime = authoritativeMs / 1000; // convert ms → seconds for seek target
      sm.seekTo("incoming", expectedIncomingTime, offscreenVideoBRef.current);
      elementB = offscreenVideoBRef.current;
      inSourceType = "OFFSCREEN";
    }
    const resolveInSeekMs = TIMING ? performance.now() - resolveInSeekStart : 0;

    // ── Phase-3 instrumentation: first-frame source selection (Latency #1) ──
    // Logs whether DOM A/B were resolvable at overlap start, or whether the
    // OFFSCREEN fallback (which loads late) was forced.
    if (!firstSourceResolvedRef.current) {
      firstSourceResolvedRef.current = true;
      dbg("webgl", "FIRST_FRAME_SOURCE", {
        timeMs: timeMsRef.current.toFixed(1),
        outSourceType,
        inSourceType,
        domAFound: !!domA,
        domBFound: !!domB,
        outOffscreenReady: offscreenVideoARef.current?.readyState ?? -1,
        inOffscreenReady: offscreenVideoBRef.current?.readyState ?? -1,
      });
    }

    // ── Phase-3 telemetry: publish source-type + SM state to HUD ──
    handoffTelemetry.outSourceType = outSourceType;
    handoffTelemetry.inSourceType = inSourceType;
    if (sm) {
      handoffTelemetry.smHasRenderedFirstFrame = sm.hasRenderedFirstFrame;
      handoffTelemetry.outRenderCount = sm.outgoing.renderCount;
      handoffTelemetry.inRenderCount = sm.incoming.renderCount;
    }
    // Phase-3: explain WHY sm.hasRenderedFirstFrame is false (the hard-cut root cause).
    let firstFrameReason: string;
    if (!sm) firstFrameReason = "no texture SM";
    else if (sm.hasRenderedFirstFrame) firstFrameReason = "OK";
    else if (inSourceType === "DOM" && sm.incoming.renderCount === 0) firstFrameReason = "incoming DOM: onRendered not called";
    else if (outSourceType === "DOM" && sm.outgoing.renderCount === 0) firstFrameReason = "outgoing DOM: onRendered not called";
    else if (!sm.canRender) firstFrameReason = "slot not ready";
    else firstFrameReason = "waiting for both slots rendered";
    handoffTelemetry.firstFrameReason = firstFrameReason;

    // ── Log video states (if debug enabled) ──
    let outgoingState = { readyState: -1, readyStateLabel: "N/A", currentTime: 0, expectedTime: 0, drift: 0, frameUsable: false, playbackRate: 1, paused: true, seeking: false, ended: false };
    let incomingState = { readyState: -1, readyStateLabel: "N/A", currentTime: 0, expectedTime: 0, drift: 0, frameUsable: false, playbackRate: 1, paused: true, seeking: false, ended: false };

    if (TIMING) {
      // Use pre-computed expected times if available, otherwise compute once.
      // Outgoing: original clip (no adjustment needed for outgoing path).
      // Incoming: authoritative adjusted mapping via computeIncomingSourceTimeAt.
      const outExpected = expectedOutgoingTime ?? computeSourceTime(at.outgoing, timeMsRef.current);
      const inExpected = expectedIncomingTime ?? (at.incoming
        ? computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMsRef.current) / 1000
        : 0);
      const outVideo = elementA instanceof HTMLVideoElement ? elementA : null;
      const inVideo = elementB instanceof HTMLVideoElement ? elementB : null;
      outgoingState = logVideoState("Outgoing Video", outVideo, outExpected);
      incomingState = logVideoState("Incoming Video", inVideo, inExpected);
    }

    // ── Diagnostic: Source Selection Logging ──
    if (TIMING) {
      diagnosticFrameCountRef.current++;
      
      const outVideo = elementA instanceof HTMLVideoElement ? elementA : null;
      const inVideo = elementB instanceof HTMLVideoElement ? elementB : null;

      // Track source selection counts (using explicit types, not inference)
      if (outSourceType === "DOM") {
        outgoingStatsRef.current.domSelections++;
      } else if (outSourceType === "OFFSCREEN") {
        outgoingStatsRef.current.offscreenSelections++;
      } else {
        outgoingStatsRef.current.nullSelections++;
      }
      
      if (inSourceType === "DOM") {
        incomingStatsRef.current.domSelections++;
      } else if (inSourceType === "OFFSCREEN") {
        incomingStatsRef.current.offscreenSelections++;
      } else {
        incomingStatsRef.current.nullSelections++;
      }

      // Timeline tracking (all in seconds)
      const currentTimelineSec = timeMsRef.current / 1000;
      const prevTimeline = prevTimelineTimeRef.current;
      const timelineAdvanced = prevTimeline >= 0 ? currentTimelineSec > prevTimeline : true;
      const frameDurationSec = 1 / (fpsRef.current ?? 30);

      // ── Outgoing source analysis ──
      const outCurrentTime = outVideo?.currentTime ?? 0;
      const outPrevTime = prevOutgoingTimeRef.current;
      const outAdvanced = (outCurrentTime - outPrevTime) > DIAG_EPSILON;
      const outDriftSec = currentTimelineSec - outCurrentTime;
      
      // Use pre-computed expected time (no recomputation)
      const outExpectedMediaTime = expectedOutgoingTime ?? computeSourceTime(at.outgoing, timeMsRef.current);
      const outMediaErrorSec = outCurrentTime - outExpectedMediaTime;
      
      // Classify motion state (sustained lack of progress)
      let outMotionState: MotionState;
      if (outAdvanced) {
        outMotionState = "ADVANCING";
        outStallCountRef.current = 0;
      } else {
        outStallCountRef.current++;
        if (outStallCountRef.current > DIAG_STALL_THRESHOLD) {
          outMotionState = "FROZEN";
        } else {
          outMotionState = "STALLED";
        }
      }
      
      // Classify sync state (corrected sign convention)
      let outSyncState: SyncState;
      if (Math.abs(outMediaErrorSec) < frameDurationSec) {
        outSyncState = "ON_TIME";
      } else if (outMediaErrorSec > 0) {
        outSyncState = "AHEAD";
      } else {
        outSyncState = "LATE";
      }
      
      // Update stats
      if (outMotionState === "ADVANCING") outgoingStatsRef.current.advancingFrames++;
      else if (outMotionState === "STALLED") outgoingStatsRef.current.stalledFrames++;
      else outgoingStatsRef.current.frozenFrames++;
      
      if (outSyncState === "ON_TIME") outgoingStatsRef.current.onTimeFrames++;
      else if (outSyncState === "LATE") outgoingStatsRef.current.lateFrames++;
      else outgoingStatsRef.current.aheadFrames++;
      
      // Track first occurrences
      if (outMotionState === "STALLED" && outgoingStatsRef.current.firstStalledFrame === null) {
        outgoingStatsRef.current.firstStalledFrame = diagnosticFrameCountRef.current;
      }
      if (outMotionState === "FROZEN" && outgoingStatsRef.current.firstFrozenFrame === null) {
        outgoingStatsRef.current.firstFrozenFrame = diagnosticFrameCountRef.current;
      }
      if (outSourceType === "OFFSCREEN" && outgoingStatsRef.current.firstOffscreenFrame === null) {
        outgoingStatsRef.current.firstOffscreenFrame = diagnosticFrameCountRef.current;
      }

      // ── Incoming source analysis ──
      const inCurrentTime = inVideo?.currentTime ?? 0;
      const inPrevTime = prevIncomingTimeRef.current;
      const inAdvanced = (inCurrentTime - inPrevTime) > DIAG_EPSILON;
      const inDriftSec = currentTimelineSec - inCurrentTime;
      
      // Use pre-computed expected time (no recomputation).
      // Incoming: authoritative adjusted mapping via computeIncomingSourceTimeAt.
      const inExpectedMediaTime = expectedIncomingTime ?? (at.incoming
        ? computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMsRef.current) / 1000
        : 0);
      const inMediaErrorSec = inCurrentTime - inExpectedMediaTime;
      
      // Classify motion state
      let inMotionState: MotionState;
      if (inAdvanced) {
        inMotionState = "ADVANCING";
        inStallCountRef.current = 0;
      } else {
        inStallCountRef.current++;
        if (inStallCountRef.current > DIAG_STALL_THRESHOLD) {
          inMotionState = "FROZEN";
        } else {
          inMotionState = "STALLED";
        }
      }
      
      // Classify sync state
      let inSyncState: SyncState;
      if (Math.abs(inMediaErrorSec) < frameDurationSec) {
        inSyncState = "ON_TIME";
      } else if (inMediaErrorSec > 0) {
        inSyncState = "AHEAD";
      } else {
        inSyncState = "LATE";
      }
      
      // Update stats
      if (inMotionState === "ADVANCING") incomingStatsRef.current.advancingFrames++;
      else if (inMotionState === "STALLED") incomingStatsRef.current.stalledFrames++;
      else incomingStatsRef.current.frozenFrames++;
      
      if (inSyncState === "ON_TIME") incomingStatsRef.current.onTimeFrames++;
      else if (inSyncState === "LATE") incomingStatsRef.current.lateFrames++;
      else incomingStatsRef.current.aheadFrames++;
      
      // Track first occurrences
      if (inMotionState === "STALLED" && incomingStatsRef.current.firstStalledFrame === null) {
        incomingStatsRef.current.firstStalledFrame = diagnosticFrameCountRef.current;
      }
      if (inMotionState === "FROZEN" && incomingStatsRef.current.firstFrozenFrame === null) {
        incomingStatsRef.current.firstFrozenFrame = diagnosticFrameCountRef.current;
      }
      if (inSourceType === "OFFSCREEN" && incomingStatsRef.current.firstOffscreenFrame === null) {
        incomingStatsRef.current.firstOffscreenFrame = diagnosticFrameCountRef.current;
      }

      // ── Check if using cached DOM ref ──
      const outCacheHit = cachedDomARef.current?.id === at.transition.outgoingClipId && 
                          cachedDomARef.current.el === elementA;
      const inCacheHit = cachedDomBRef.current?.id === at.transition.incomingClipId && 
                         cachedDomBRef.current.el === elementB;
      
      const outSourceOrigin = outSourceType === "DOM" 
        ? (outCacheHit ? "cachedRef" : "freshLookup")
        : outSourceType === "OFFSCREEN"
          ? "offscreen"
          : "none";
      const inSourceOrigin = inSourceType === "DOM" 
        ? (inCacheHit ? "cachedRef" : "freshLookup")
        : inSourceType === "OFFSCREEN"
          ? "offscreen"
          : "none";
      
      if (outCacheHit) outCacheHitCountRef.current++;
      if (inCacheHit) inCacheHitCountRef.current++;
      
      // Track max drift (convert to ms for display)
      maxDriftRef.current = Math.max(maxDriftRef.current, Math.abs(outDriftSec * 1000), Math.abs(inDriftSec * 1000));

      // ── Source tracking (separate type changes from object changes) ──
      const outSourceTypeChanged = outSourceType !== prevOutSourceTypeRef.current;
      const outObjectChanged = elementA !== prevSourceARef.current;
      const inSourceTypeChanged = inSourceType !== prevInSourceTypeRef.current;
      const inObjectChanged = elementB !== prevSourceBRef.current;
      prevOutSourceTypeRef.current = outSourceType;
      prevInSourceTypeRef.current = inSourceType;
      prevSourceARef.current = elementA;
      prevSourceBRef.current = elementB;

      // Phase-3: log source-type instability (DOM ↔ OFFSCREEN bounce).
      if (outSourceTypeChanged || inSourceTypeChanged) {
        dbg("webgl", "SOURCE_TYPE_CHANGED", {
          timeMs: timeMsRef.current.toFixed(1),
          outSourceType,
          inSourceType,
          outDomFound: !!domA,
          inDomFound: !!domB,
          outOffscreenReady: offscreenVideoARef.current?.readyState ?? -1,
          inOffscreenReady: offscreenVideoBRef.current?.readyState ?? -1,
        });
      }

      // ── Renderer path tracking (standalone event only) ──
      const rendererPathChanged = rendererPathRef.current !== prevRendererPathRef.current;
      if (rendererPathChanged && diagnosticFrameCountRef.current > 0) {
        rendererSwitchesRef.current++;
        rendererSwitchFrameRef.current = diagnosticFrameCountRef.current;
        rendererSwitchTimeRef.current = currentTimelineSec;
        
        // Standalone event
        console.log(`[Renderer Path Change] Frame ${diagnosticFrameCountRef.current}`);
        console.log(`  Timeline: ${currentTimelineSec.toFixed(3)}s`);
        console.log(`  ${prevRendererPathRef.current} → ${rendererPathRef.current}`);
        console.log(``);
      }
      prevRendererPathRef.current = rendererPathRef.current;

      // Build diagnostic key for state change detection
      const diagKey = [
        outSourceType,
        outMotionState,
        inSourceType,
        inMotionState,
      ].join("|");

      // Log on first frame or state change
      const isFirstFrame = diagnosticFrameCountRef.current === 1;
      const hasStateChange = diagKey !== lastDiagnosticOutputRef.current;

      if (isFirstFrame || hasStateChange) {
        console.log(`[Transition] ${at.transition.id} — Frame ${diagnosticFrameCountRef.current}`);
        console.log(`  Clip A: ${at.transition.outgoingClipId}`);
        console.log(`  Clip B: ${at.transition.incomingClipId ?? "unknown"}`);
        console.log(`  Outgoing:`);
        console.log(`    Selected: ${outSourceType}`);
        console.log(`    Source Origin: ${outSourceOrigin}`);
        console.log(`    Source Type: ${outSourceType}${outSourceTypeChanged ? " (CHANGED)" : ""}`);
        console.log(`    Object: ${elementA ? getObjectId(elementA) : "none"}${outObjectChanged ? " (CHANGED)" : ""}`);
        console.log(`    Cache Hit: ${outCacheHit ? "YES" : "NO"}`);
        console.log(`    DOM Available: ${!!domA}`);
        console.log(`    Offscreen Available: ${!!offscreenVideoARef.current && offscreenVideoARef.current.readyState >= 2}`);
        console.log(`    Motion: ${outMotionState} (stalled ${outStallCountRef.current} frames)`);
        console.log(`    Sync: ${outSyncState} (${(outMediaErrorSec * 1000).toFixed(0)}ms)`);
        console.log(`    Timeline Advanced: ${timelineAdvanced ? "YES" : "NO"}`);
        console.log(`    Drift: ${(outDriftSec * 1000).toFixed(0)}ms`);
        console.log(`    Expected Media Time: ${outExpectedMediaTime.toFixed(3)}s`);
        console.log(`    Actual Media Time: ${outCurrentTime.toFixed(3)}s`);
        if (outVideo) {
          console.log(`    readyState: ${outVideo.readyState} (${["HAVE_NOTHING","HAVE_METADATA","HAVE_CURRENT_DATA","HAVE_FUTURE_DATA","HAVE_ENOUGH_DATA"][outVideo.readyState] ?? "?"})`);
          console.log(`    seeking: ${outVideo.seeking}`);
        }
        
        console.log(`  Incoming:`);
        console.log(`    Selected: ${inSourceType}`);
        console.log(`    Source Origin: ${inSourceOrigin}`);
        console.log(`    Source Type: ${inSourceType}${inSourceTypeChanged ? " (CHANGED)" : ""}`);
        console.log(`    Object: ${elementB ? getObjectId(elementB) : "none"}${inObjectChanged ? " (CHANGED)" : ""}`);
        console.log(`    Cache Hit: ${inCacheHit ? "YES" : "NO"}`);
        console.log(`    DOM Available: ${!!domB}`);
        console.log(`    Offscreen Available: ${!!offscreenVideoBRef.current && offscreenVideoBRef.current.readyState >= 2}`);
        console.log(`    Motion: ${inMotionState} (stalled ${inStallCountRef.current} frames)`);
        console.log(`    Sync: ${inSyncState} (${(inMediaErrorSec * 1000).toFixed(0)}ms)`);
        console.log(`    Timeline Advanced: ${timelineAdvanced ? "YES" : "NO"}`);
        console.log(`    Drift: ${(inDriftSec * 1000).toFixed(0)}ms`);
        console.log(`    Expected Media Time: ${inExpectedMediaTime.toFixed(3)}s`);
        console.log(`    Actual Media Time: ${inCurrentTime.toFixed(3)}s`);
        if (inVideo) {
          console.log(`    readyState: ${inVideo.readyState} (${["HAVE_NOTHING","HAVE_METADATA","HAVE_CURRENT_DATA","HAVE_FUTURE_DATA","HAVE_ENOUGH_DATA"][inVideo.readyState] ?? "?"})`);
          console.log(`    seeking: ${inVideo.seeking}`);
        }
        console.log(``);
        
        lastDiagnosticOutputRef.current = diagKey;
      }

      // Update refs
      prevOutgoingTimeRef.current = outCurrentTime;
      prevIncomingTimeRef.current = inCurrentTime;
      prevTimelineTimeRef.current = currentTimelineSec;
    }

    // ── END boundary probe (before early returns) ──
    // Must fire BEFORE early returns to capture frames near the boundary.
    const probeDelta = timeMsRef.current - overlapEnd;
    if (probeDelta >= -PROBE_WINDOW_MS && probeDelta <= PROBE_WINDOW_MS) {
      const lastProbeTime = boundaryProbeTimeRef.current;
      const frameDurationMs = 1000 / (fpsRef.current ?? 30);
      if (Math.abs(timeMsRef.current - lastProbeTime) > frameDurationMs * 0.5) {
        boundaryProbeTimeRef.current = timeMsRef.current;

        const rwProbe = at.overlap.renderWindow;
        const probeProgress = rwProbe.status === "unrenderable"
          ? -1
          : Math.max(0, Math.min(1, (timeMsRef.current - rwProbe.start) / rwProbe.duration));

        const outExpected = computeSourceTime(at.outgoing, timeMsRef.current);
        const inExpected = at.incoming
          ? computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMsRef.current) / 1000
          : 0;
        const outVid = elementA instanceof HTMLVideoElement ? elementA : null;
        const inVid = elementB instanceof HTMLVideoElement ? elementB : null;
        const outCT = outVid?.currentTime ?? 0;
        const inCT = inVid?.currentTime ?? 0;

        const probe: BoundaryProbe = {
          timeMs: timeMsRef.current,
          progress: probeProgress,
          probeDelta,
          overlapEnd,
          branch:
            timeMsRef.current > overlapEnd + GRACE_MS && sourcesReady
              ? "EXITED"
              : timeMsRef.current > overlapEnd || !sourcesReady
                ? "GRACE_HOLD"
                : "RENDERING",
          outSourceType,
          inSourceType,
          outMotionState: "ADVANCING",
          inMotionState: "ADVANCING",
          outSyncState: Math.abs(timeMsRef.current / 1000 - outCT) < (1 / (fpsRef.current ?? 30))
            ? "ON_TIME" : "LATE",
          inSyncState: Math.abs(timeMsRef.current / 1000 - inCT) < (1 / (fpsRef.current ?? 30))
            ? "ON_TIME" : "LATE",
          outDriftMs: (timeMsRef.current / 1000 - outCT) * 1000,
          inDriftMs: (timeMsRef.current / 1000 - inCT) * 1000,
          outCurrentTime: outCT,
          inCurrentTime: inCT,
          outExpectedTime: outExpected,
          inExpectedTime: inExpected,
          hasRendered: hasRenderedRef.current,
          firstFrameFired: firstFrameFiredRef.current,
          outVideoReadyState: outVid?.readyState ?? -1,
          inVideoReadyState: inVid?.readyState ?? -1,
        };

        if (canvas && hasRenderedRef.current) {
          try {
            const probeCanvas = document.createElement("canvas");
            probeCanvas.width = 160;
            probeCanvas.height = 90;
            const probeCtx = probeCanvas.getContext("2d");
            if (probeCtx) {
              probeCtx.drawImage(canvas, 0, 0, 160, 90);
              probe.pixelHash = hashImageData(probeCtx.getImageData(0, 0, 160, 90));
            }
          } catch {}
        }

        boundaryProbesRef.current.push(probe);
        console.log(`[Transition:ENDProbe] ${at.transition.id}`, JSON.stringify(probe));
      }
    }

    if (!elementA || !elementB) {
      logBoundaryWindow("no-element");
      handoffTelemetry.lastRenderResult = "NO_ELEMENT";
      dbgThrottled("webgl", `Compositor: waiting for source elements`, {
        hasA: !!elementA,
        hasB: !!elementB,
        offscreenAReady: offscreenVideoARef.current?.readyState ?? -1,
        offscreenBReady: offscreenVideoBRef.current?.readyState ?? -1,
      });
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }

    // ── Bake CSS filters/transforms ──
    const bakeOutStart = TIMING ? performance.now() : 0;
    const bakedA = bakeSourceFrame(elementA, at.transition.outgoingClipId, size.width, size.height, true);
    const bakeOutMs = TIMING ? performance.now() - bakeOutStart : 0;

    const bakeInStart = TIMING ? performance.now() : 0;
    const bakedB = bakeSourceFrame(elementB, at.incoming?.id ?? "", size.width, size.height, false);
    const bakeInMs = TIMING ? performance.now() - bakeInStart : 0;

    // ── Upload textures ──
    const uploadOutStart = TIMING ? performance.now() : 0;
    const texA = engine.uploadToSlot("A", bakedA);
    const uploadOutMs = TIMING ? performance.now() - uploadOutStart : 0;

    const uploadInStart = TIMING ? performance.now() : 0;
    const texB = engine.uploadToSlot("B", bakedB);
    const uploadInMs = TIMING ? performance.now() - uploadInStart : 0;

    // Log ACTUAL upload failures
    if (!texA) {
      transitionDebug.recordEvent(at.transition.id, "failure", timeMsRef.current, {
        reason: "texture A upload returned null",
        stage: "upload",
      }, "recovered");
    }
    if (!texB) {
      transitionDebug.recordEvent(at.transition.id, "failure", timeMsRef.current, {
        reason: "texture B upload returned null",
        stage: "upload",
      }, "recovered");
    }

    if (!texA || !texB) {
      logBoundaryWindow("texture-fail");
      handoffTelemetry.lastRenderResult = "TEXTURE_FAIL";
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }

    // ── Execute transition shader ──
    const shaderStart = TIMING ? performance.now() : 0;
    const renderSize = { width: size.width, height: size.height, frameRate: fpsRef.current ?? 30 };
    // Shader progress uses renderWindow — skip if unrenderable
    const rw = at.overlap.renderWindow;
    if (rw.status === "unrenderable") {
      logBoundaryWindow("unrenderable");
      handoffTelemetry.lastRenderResult = "UNRENDERABLE";
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
      return;
    }
    // Boundary-aware progress — keep WebGL/DOM ownership consistent with the
    // boundary-hold gate (holdAtEnd === compositorReady && !boundaryFrameReady,
    // and the hold itself triggers at time > overlapEnd per line 847). While we
    // are past overlapEnd but still waiting for DOM B, hold at full B (progress=1)
    // so the compositor never shows an intermediate frame during the handoff.
    // Uses strict '>' to match isActive()'s inclusive presentationWindow.end.
    let progress: number;
    if (timeMsRef.current > overlapEnd && holdAtEndRef.current && at.incoming) {
      progress = 1;
    } else {
      progress = Math.max(0, Math.min(1, (timeMsRef.current - rw.start) / rw.duration));
    }
    const outputTex = engine.execute(
      at.transition.kind,
      texA,
      texB,
      progress,
      renderSize,
      at.transition.easing ?? "linear",
      // Typed project bag → shader uniforms (see transitions/params.ts).
      encodeTransitionParams(getTransitionDef(at.transition.kind), at.transition.params),
      undefined,
    );
    const shaderMs = TIMING ? performance.now() - shaderStart : 0;

    // Log ACTUAL shader failure
    if (!outputTex) {
      const glErr = gl ? gl.getError() : "unknown";
      transitionDebug.recordEvent(at.transition.id, "failure", timeMsRef.current, {
        reason: "shader execution returned null",
        stage: "shader",
        glError: glErr,
      }, "recovered");
      handoffTelemetry.lastRenderResult = "NO_OUTPUT";
    }

    // ── Blit to canvas ──
    const blitStart = TIMING ? performance.now() : 0;
    if (outputTex) {
      engine.blitToCanvas(outputTex, renderSize);
      // Mark frames as rendered in texture state machine
      if (sm) {
        // Phase-3 FIX: mark a slot rendered whenever we actually drew from it,
        // including DOM sources. Previously only OFFSCREEN/BLACK called
        // onRendered, so hasRenderedFirstFrame could NEVER become true for DOM
        // transitions → compositorReady stayed false → B hidden → hard cut.
        if (outSourceType === "OFFSCREEN" || outSourceType === "DOM") sm.onRendered("outgoing");
        if (inSourceType === "OFFSCREEN" || inSourceType === "BLACK" || inSourceType === "DOM") sm.onRendered("incoming");

        // ── Phase-3 instrumentation: first-render / first-valid-composite ──
        // Latency #2: onRendered is ONLY called for OFFSCREEN/BLACK sources, so
        // for the DOM path TEXTURE_B_FIRST_RENDER / FIRST_VALID_COMPOSITE never
        // fire → compositorReady can never flip → B stays hidden.
        if (sm.outgoing.renderCount >= 1 && !texARenderedRef.current) {
          texARenderedRef.current = true;
          dbg("webgl", "TEXTURE_A_FIRST_RENDER", { timeMs: timeMsRef.current.toFixed(1), outSourceType });
        }
        if (sm.incoming.renderCount >= 1 && !texBRenderedRef.current) {
          texBRenderedRef.current = true;
          dbg("webgl", "TEXTURE_B_FIRST_RENDER", { timeMs: timeMsRef.current.toFixed(1), inSourceType });
        }
        if (sm.hasRenderedFirstFrame && !firstValidCompositeRef.current) {
          firstValidCompositeRef.current = true;
          dbg("webgl", "FIRST_VALID_COMPOSITE", {
            timeMs: timeMsRef.current.toFixed(1),
            outSourceType,
            inSourceType,
            outRenderCount: sm.outgoing.renderCount,
            inRenderCount: sm.incoming.renderCount,
          });
        }
        handoffTelemetry.lastRenderResult = "FRAME_RENDERED";

        // Gate onFirstFrame behind both slots having rendered at least once.
        // This prevents DOM clips from being hidden before textures are ready.
        if (!firstFrameFiredRef.current && sm.hasRenderedFirstFrame) {
          firstFrameFiredRef.current = true;
          dbg("webgl", `Compositor: onFirstFrame (both slots rendered)`, {
            outgoing: sm.outgoing.state,
            incoming: sm.incoming.state,
            timeMs: timeMsRef.current.toFixed(1),
          });
          onFirstFrameRef.current?.();
        }
      }
    }
    const blitMs = TIMING ? performance.now() - blitStart : 0;

    // Frame timing
    const frameTime = performance.now() - frameStart;
    const budget = new FrameBudgetDetector({ fps: fpsRef.current ?? 30, multiplier: 2.0 });
    const isOverBudget = frameTime > budget.budgetMs;

    // Record frame timing for performance stats
    if (TIMING) {
      const frameTiming: FrameTiming = {
        resolveOutFind: resolveOutFindMs,
        resolveOutSeek: resolveOutSeekMs,
        resolveInFind: resolveInFindMs,
        resolveInSeek: resolveInSeekMs,
        bakeOut: bakeOutMs,
        bakeIn: bakeInMs,
        uploadOut: uploadOutMs,
        uploadIn: uploadInMs,
        shader: shaderMs,
        blit: blitMs,
        total: frameTime,
        progress,
        frameNumber: trace?.frameTimes.length ?? 0,
        outgoingReadyState: outgoingState.readyState,
        incomingReadyState: incomingState.readyState,
        incomingDrift: incomingState.drift,
        incomingFrameUsable: incomingState.frameUsable,
      };
      transitionPerfStats.recordFrame(frameTiming);

      // Check for spikes in any stage
      const hasSpike =
        transitionPerfStats.isSpike(resolveOutFindMs, "resolveOutFind") ||
        transitionPerfStats.isSpike(resolveOutSeekMs, "resolveOutSeek") ||
        transitionPerfStats.isSpike(resolveInFindMs, "resolveInFind") ||
        transitionPerfStats.isSpike(resolveInSeekMs, "resolveInSeek") ||
        transitionPerfStats.isSpike(bakeOutMs, "bakeOut") ||
        transitionPerfStats.isSpike(bakeInMs, "bakeIn") ||
        transitionPerfStats.isSpike(uploadOutMs, "uploadOut") ||
        transitionPerfStats.isSpike(uploadInMs, "uploadIn") ||
        transitionPerfStats.isSpike(shaderMs, "shader") ||
        transitionPerfStats.isSpike(blitMs, "blit");

      // Log detailed breakdown only on spike or over-budget
      if (isOverBudget || hasSpike) {
        const total = resolveOutFindMs + resolveOutSeekMs + resolveInFindMs + resolveInSeekMs +
                      bakeOutMs + bakeInMs + uploadOutMs + uploadInMs + shaderMs + blitMs;
        const pct = (v: number) => total > 0 ? ((v / total) * 100).toFixed(0) : "0";

        console.log(`[Transition] Frame ${trace?.frameTimes.length ?? 0} ${isOverBudget ? "OVER BUDGET" : "SPIKE"}: ${frameTime.toFixed(1)}ms (progress: ${progress.toFixed(2)})`);
        console.log(`  Resolve Out (Find):       ${resolveOutFindMs.toFixed(1)}ms  (${pct(resolveOutFindMs)}%)`);
        console.log(`  Resolve Out (Seek):       ${resolveOutSeekMs.toFixed(1)}ms  (${pct(resolveOutSeekMs)}%)`);
        console.log(`  Resolve In (Find):        ${resolveInFindMs.toFixed(1)}ms  (${pct(resolveInFindMs)}%)`);
        console.log(`  Resolve In (Seek):        ${resolveInSeekMs.toFixed(1)}ms  (${pct(resolveInSeekMs)}%)`);
        console.log(`  Bake Out:                 ${bakeOutMs.toFixed(1)}ms  (${pct(bakeOutMs)}%)`);
        console.log(`  Bake In:                  ${bakeInMs.toFixed(1)}ms  (${pct(bakeInMs)}%)`);
        console.log(`  Upload Out:               ${uploadOutMs.toFixed(1)}ms  (${pct(uploadOutMs)}%)`);
        console.log(`  Upload In:                ${uploadInMs.toFixed(1)}ms  (${pct(uploadInMs)}%)`);
        console.log(`  Shader:                   ${shaderMs.toFixed(1)}ms  (${pct(shaderMs)}%)`);
        console.log(`  Blit:                     ${blitMs.toFixed(1)}ms  (${pct(blitMs)}%)`);
      }
    }

    if (trace) {
      trace.recordFrame(frameTime, budget.budgetMs);

      // Only log over-budget frames with full stage breakdown
      if (isOverBudget) {
        transitionDebug.recordEvent(at.transition.id, "over-budget", timeMsRef.current, {
          frameTime: frameTime.toFixed(1),
          budgetMs: budget.budgetMs.toFixed(1),
          resolveOutFindMs: resolveOutFindMs.toFixed(1),
          resolveOutSeekMs: resolveOutSeekMs.toFixed(1),
          resolveInFindMs: resolveInFindMs.toFixed(1),
          resolveInSeekMs: resolveInSeekMs.toFixed(1),
          bakeOutMs: bakeOutMs.toFixed(1),
          bakeInMs: bakeInMs.toFixed(1),
          uploadOutMs: uploadOutMs.toFixed(1),
          uploadInMs: uploadInMs.toFixed(1),
          shaderMs: shaderMs.toFixed(1),
          blitMs: blitMs.toFixed(1),
        });
      }
    }

    frameEnd();
    rafRef.current = requestAnimationFrame(renderFrame);
  }, [computeSourceTime, clearCanvas, bakeSourceFrame]);

  // Start/stop render loop
  useEffect(() => {
    if (activeTransition) {
      rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
    }
    return () => cancelAnimationFrame(rafRef.current);
  }, [!!activeTransition, renderFrame]);

  if (!activeTransition || !canvasSize) return null;

  return (
    <canvas
      ref={canvasRef}
      width={canvasSize.width}
      height={canvasSize.height}
      style={{
        position: "absolute",
        inset: 0,
        zIndex: 10,
        pointerEvents: "none",
        width: "100%",
        height: "100%",
      }}
    />
  );
};
