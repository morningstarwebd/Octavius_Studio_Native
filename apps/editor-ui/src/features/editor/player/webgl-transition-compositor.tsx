/**
 * webgl-transition-compositor.tsx
 * Canvas overlay that composites two clips using the WebGL transition engine.
 */

import React, { useRef, useEffect, useCallback, useMemo } from "react";
import { createTransitionEngine, TransitionEngine } from "../render/transition-engine";
import { trackRaf, untrackRaf } from "./playback-resource-counters";
import { REGISTERED_TRANSITION_KINDS } from "../render/transition-shaders";
import { useEngineSelector } from "../engine/engine-provider";
import {
  selectTransitions,
  selectAllClips,
  selectCanvasSize,
  selectFps,
} from "../engine/selectors";
import {
  buildAdjustedIncoming,
  buildAdjustedOutgoing,
} from "../engine/transition-context";
import { dbg } from "../utils/debug-logger";
import { rafMonitor } from "../render/raf-monitor";
import { DiagLevel } from "../render/diagnostics";
import { isTransitionDebugEnabled } from "../render/transition-debug";
import {
  type WebGLTransitionCompositorProps,
  buildTransitionOverlap,
} from "./webgl-transition/types";
import { SourceBaker } from "./webgl-transition/source-baker";
import { DiagnosticsTracker } from "./webgl-transition/diagnostics";
import { useOffscreenVideos } from "./webgl-transition/video-loader";
import { executeRenderPipeline } from "./webgl-transition/render-pipeline";

export type { WebGLTransitionCompositorProps };

if (isTransitionDebugEnabled()) {
  console.log("[Transition:MODULE-LOADED] webgl-transition-compositor.tsx");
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

  const texARenderedRef = useRef(false);
  const texBRenderedRef = useRef(false);
  const firstValidCompositeRef = useRef(false);
  const firstSourceResolvedRef = useRef(false);

  const holdAtEndRef = useRef(holdAtEnd);
  holdAtEndRef.current = holdAtEnd;
  const onBoundaryFrameReadyRef = useRef(onBoundaryFrameReady);
  onBoundaryFrameReadyRef.current = onBoundaryFrameReady;
  const boundaryFiredRef = useRef(false);
  const holdStartRef = useRef(-1);

  const transitions = useEngineSelector(selectTransitions);
  const clips = useEngineSelector(selectAllClips);
  const canvasSize = useEngineSelector(selectCanvasSize);
  const fps = useEngineSelector(selectFps);

  const cachedDomARef = useRef<{ id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null>(null);
  const cachedDomBRef = useRef<{ id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null>(null);
  const blackCanvasBRef = useRef<HTMLCanvasElement | null>(null);

  const prevOutgoingTimeRef = useRef<number>(-1);
  const prevIncomingTimeRef = useRef<number>(-1);
  const prevTimelineTimeRef = useRef<number>(-1);
  const outStallCountRef = useRef(0);
  const inStallCountRef = useRef(0);
  const outCacheHitCountRef = useRef(0);
  const inCacheHitCountRef = useRef(0);
  const boundaryWindowEntryCountRef = useRef(0);

  const sourceBakerRef = useRef<SourceBaker | null>(null);
  if (!sourceBakerRef.current) sourceBakerRef.current = new SourceBaker();
  const diagnosticsRef = useRef<DiagnosticsTracker | null>(null);
  if (!diagnosticsRef.current) diagnosticsRef.current = new DiagnosticsTracker();

  const activeTransition = useMemo(() => {
    const transition = transitions.find((t) => t.id === transitionId);
    if (!transition || !REGISTERED_TRANSITION_KINDS.includes(transition.kind)) return null;
    if (outgoingSource.type !== "clip") return null;

    const outgoing = outgoingSource.clip;
    const incoming = incomingSource.type === "clip" ? { type: "clip" as const, clip: incomingSource.clip } : null;
    const overlap = buildTransitionOverlap(placement, transition, { type: "clip", clip: outgoing as any }, incoming);
    if (!overlap) return null;

    const incomingClip = incoming?.clip ?? null;
    const adjustedOutgoing = buildAdjustedOutgoing(outgoing as any, overlap);
    const adjustedIncoming = incomingClip ? buildAdjustedIncoming(incomingClip as any, overlap) : null;

    return {
      transition,
      outgoing,
      incoming: incomingClip,
      overlap,
      adjustedOutgoing,
      adjustedIncoming,
    };
  }, [transitionId, placement, outgoingSource, incomingSource, transitions]);

  const { offscreenVideoARef, offscreenVideoBRef, videosReadyRef, textureSmRef } = useOffscreenVideos({
    activeTransition,
    placement,
    incomingSource,
    clips,
    fps,
    timeMs,
  });

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !activeTransition) return;

    let disposed = false;
    engineReadyRef.current = false;
    const engine = createTransitionEngine();

    (async () => {
      const ok = await engine.initialize(canvas);
      if (ok && !disposed) {
        engineRef.current = engine;
        engineReadyRef.current = true;
      } else {
        engine.destroy();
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
    };
  }, [!!activeTransition]);

  const computeSourceTime = useCallback((clip: any, tMs: number): number => {
    const trimFrom = (clip.trim?.from ?? 0) / 1000;
    const trimTo = (clip.trim?.to ?? 0) / 1000;
    const playbackRate = Math.max(0.0625, (clip.details?.playbackRate as number) || 1);
    const elapsed = (tMs - clip.display.from) / 1000;
    const sourceTime = trimFrom + elapsed * playbackRate;
    return Math.max(trimFrom, Math.min(sourceTime, trimTo > 0 ? trimTo : Infinity));
  }, []);

  const clearCanvas = useCallback(() => {
    const engine = engineRef.current;
    const canvas = canvasRef.current;
    if (!engine || !canvas) return;
    const gl = engine.getGL();
    if (!gl) return;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
  }, []);

  const renderFrame = useCallback(() => {
    const frameEnd = rafMonitor.startFrame("transition", DiagLevel.FULL, 33);
    const engine = engineRef.current;
    const canvas = canvasRef.current;

    if (engine && canvas && activeTransition && canvasSize) {
      executeRenderPipeline({
        engine,
        canvas,
        at: activeTransition,
        size: canvasSize,
        timeMs: timeMsRef.current,
        fps,
        rendererPath,
        holdAtEnd: holdAtEndRef.current,
        onBoundaryFrameReady: onBoundaryFrameReadyRef.current,
        onFirstFrame: onFirstFrameRef.current,
        clearCanvas,
        sourceBaker: sourceBakerRef.current!,
        diagnostics: diagnosticsRef.current!,
        computeSourceTime,
        hasRenderedRef,
        firstFrameFiredRef,
        texARenderedRef,
        texBRenderedRef,
        firstValidCompositeRef,
        firstSourceResolvedRef,
        boundaryFiredRef,
        holdStartRef,
        boundaryWindowEntryCountRef,
        cachedDomARef,
        cachedDomBRef,
        blackCanvasBRef,
        offscreenVideoARef,
        offscreenVideoBRef,
        videosReadyRef,
        textureSmRef,
        prevOutgoingTimeRef,
        prevIncomingTimeRef,
        prevTimelineTimeRef,
        outStallCountRef,
        inStallCountRef,
        outCacheHitCountRef,
        inCacheHitCountRef,
      });
    }

    frameEnd();
    rafRef.current = trackRaf(requestAnimationFrame(renderFrame));
  }, [activeTransition, canvasSize, fps, rendererPath, clearCanvas, computeSourceTime]);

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

export default WebGLTransitionCompositor;
