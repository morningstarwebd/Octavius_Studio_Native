import { getClipSourceElement } from "../get-clip-source";
import { computeIncomingSourceTimeAt } from "../../engine/transition-context";
import { handoffTelemetry } from "./../handoff-telemetry";
import { dbg } from "../../utils/debug-logger";
import { isTransitionDebugEnabled, logVideoState } from "../../render/transition-debug";
import type { SourceType, MotionState, SyncState } from "./types";
import type { DiagnosticsTracker } from "./diagnostics";

const DIAG_EPSILON = 0.001;
const DIAG_STALL_THRESHOLD = 3;

interface ResolveSourcesContext {
  at: any;
  timeMs: number;
  fps: number;
  cachedDomARef: { current: { id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null };
  cachedDomBRef: { current: { id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null };
  blackCanvasBRef: { current: HTMLCanvasElement | null };
  offscreenVideoARef: { current: HTMLVideoElement | null };
  offscreenVideoBRef: { current: HTMLVideoElement | null };
  textureSmRef: { current: any };
  firstSourceResolvedRef: { current: boolean };
  size: { width: number; height: number };
  computeSourceTime: (clip: any, timeMs: number) => number;
  diagnostics: DiagnosticsTracker;
  prevOutgoingTimeRef: { current: number };
  prevIncomingTimeRef: { current: number };
  prevTimelineTimeRef: { current: number };
  outStallCountRef: { current: number };
  inStallCountRef: { current: number };
  outCacheHitCountRef: { current: number };
  inCacheHitCountRef: { current: number };
}

export interface ResolvedSources {
  elementA: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null;
  elementB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null;
  outSourceType: SourceType;
  inSourceType: SourceType;
  domA: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null;
  domB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null;
}

export function resolveSources(ctx: ResolveSourcesContext): ResolvedSources {
  const {
    at,
    timeMs,
    fps,
    cachedDomARef,
    cachedDomBRef,
    blackCanvasBRef,
    offscreenVideoARef,
    offscreenVideoBRef,
    textureSmRef,
    firstSourceResolvedRef,
    size,
    computeSourceTime,
    diagnostics,
    prevOutgoingTimeRef,
    prevIncomingTimeRef,
    prevTimelineTimeRef,
    outStallCountRef,
    inStallCountRef,
    outCacheHitCountRef,
    inCacheHitCountRef,
  } = ctx;

  const TIMING = isTransitionDebugEnabled();
  let elementA: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null = null;
  let elementB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null = null;
  let outSourceType: SourceType = "NONE";
  let inSourceType: SourceType = "NONE";
  let expectedOutgoingTime: number | undefined;
  let expectedIncomingTime: number | undefined;

  let domA: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null = null;
  if (at.outgoing) {
    const curA = cachedDomARef.current;
    domA =
      curA && curA.id === at.transition.outgoingClipId && curA.el
        ? curA.el
        : getClipSourceElement(at.transition.outgoingClipId, at.outgoing.type ?? "video");
    if (domA) {
      cachedDomARef.current = { id: at.transition.outgoingClipId, el: domA };
      elementA = domA;
      outSourceType = "DOM";
    } else {
      cachedDomARef.current = null;
    }
  }

  const sm = textureSmRef.current;
  if (!elementA && offscreenVideoARef.current && offscreenVideoARef.current.readyState >= 2 && sm) {
    expectedOutgoingTime = computeSourceTime(at.outgoing, timeMs);
    sm.seekTo("outgoing", expectedOutgoingTime, offscreenVideoARef.current);
    elementA = offscreenVideoARef.current;
    outSourceType = "OFFSCREEN";
  }

  let domB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null = null;
  if (!at.incoming) {
    if (!blackCanvasBRef.current) {
      const black = document.createElement("canvas");
      black.width = size.width;
      black.height = size.height;
      const bCtx = black.getContext("2d");
      if (bCtx) {
        bCtx.fillStyle = "#000000";
        bCtx.fillRect(0, 0, size.width, size.height);
      }
      blackCanvasBRef.current = black;
    }
    elementB = blackCanvasBRef.current;
    inSourceType = "BLACK";
    cachedDomBRef.current = null;
  } else {
    const curB = cachedDomBRef.current;
    domB =
      curB && curB.id === at.transition.incomingClipId && curB.el
        ? curB.el
        : getClipSourceElement(at.transition.incomingClipId!, at.incoming.type ?? "video");
    if (domB) {
      cachedDomBRef.current = { id: at.transition.incomingClipId!, el: domB };
      elementB = domB;
      inSourceType = "DOM";
    } else {
      cachedDomBRef.current = null;
    }
  }

  if (at.incoming && !elementB && offscreenVideoBRef.current && offscreenVideoBRef.current.readyState >= 2 && sm) {
    const authoritativeMs = computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMs);
    expectedIncomingTime = authoritativeMs / 1000;
    sm.seekTo("incoming", expectedIncomingTime, offscreenVideoBRef.current);
    elementB = offscreenVideoBRef.current;
    inSourceType = "OFFSCREEN";
  }

  if (!firstSourceResolvedRef.current) {
    firstSourceResolvedRef.current = true;
    dbg("webgl", "FIRST_FRAME_SOURCE", {
      timeMs: timeMs.toFixed(1),
      outSourceType,
      inSourceType,
      domAFound: !!domA,
      domBFound: !!domB,
      outOffscreenReady: offscreenVideoARef.current?.readyState ?? -1,
      inOffscreenReady: offscreenVideoBRef.current?.readyState ?? -1,
    });
  }

  handoffTelemetry.outSourceType = outSourceType;
  handoffTelemetry.inSourceType = inSourceType;
  if (sm) {
    handoffTelemetry.smHasRenderedFirstFrame = sm.hasRenderedFirstFrame;
    handoffTelemetry.outRenderCount = sm.outgoing.renderCount;
    handoffTelemetry.inRenderCount = sm.incoming.renderCount;
  }

  let firstFrameReason: string;
  if (!sm) firstFrameReason = "no texture SM";
  else if (sm.hasRenderedFirstFrame) firstFrameReason = "OK";
  else if (inSourceType === "DOM" && sm.incoming.renderCount === 0)
    firstFrameReason = "incoming DOM: onRendered not called";
  else if (outSourceType === "DOM" && sm.outgoing.renderCount === 0)
    firstFrameReason = "outgoing DOM: onRendered not called";
  else if (!sm.canRender) firstFrameReason = "slot not ready";
  else firstFrameReason = "waiting for both slots rendered";
  handoffTelemetry.firstFrameReason = firstFrameReason;

  if (TIMING) {
    const outExpected = expectedOutgoingTime ?? computeSourceTime(at.outgoing, timeMs);
    const inExpected =
      expectedIncomingTime ??
      (at.incoming ? computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMs) / 1000 : 0);
    const outVideo = elementA instanceof HTMLVideoElement ? elementA : null;
    const inVideo = elementB instanceof HTMLVideoElement ? elementB : null;
    logVideoState("Outgoing Video", outVideo, outExpected);
    logVideoState("Incoming Video", inVideo, inExpected);

    diagnostics.diagnosticFrameCount++;

    if (outSourceType === "DOM") diagnostics.outgoingStats.domSelections++;
    else if (outSourceType === "OFFSCREEN") diagnostics.outgoingStats.offscreenSelections++;
    else diagnostics.outgoingStats.nullSelections++;

    if (inSourceType === "DOM") diagnostics.incomingStats.domSelections++;
    else if (inSourceType === "OFFSCREEN") diagnostics.incomingStats.offscreenSelections++;
    else diagnostics.incomingStats.nullSelections++;

    const currentTimelineSec = timeMs / 1000;
    const frameDurationSec = 1 / fps;

    const outCurrentTime = outVideo?.currentTime ?? 0;
    const outPrevTime = prevOutgoingTimeRef.current;
    const outAdvanced = outCurrentTime - outPrevTime > DIAG_EPSILON;
    const outExpectedMediaTime = expectedOutgoingTime ?? computeSourceTime(at.outgoing, timeMs);
    const outMediaErrorSec = outCurrentTime - outExpectedMediaTime;

    let outMotionState: MotionState;
    if (outAdvanced) {
      outMotionState = "ADVANCING";
      outStallCountRef.current = 0;
    } else {
      outStallCountRef.current++;
      outMotionState = outStallCountRef.current > DIAG_STALL_THRESHOLD ? "FROZEN" : "STALLED";
    }

    let outSyncState: SyncState;
    if (Math.abs(outMediaErrorSec) < frameDurationSec) outSyncState = "ON_TIME";
    else if (outMediaErrorSec > 0) outSyncState = "AHEAD";
    else outSyncState = "LATE";

    if (outMotionState === "ADVANCING") diagnostics.outgoingStats.advancingFrames++;
    else if (outMotionState === "STALLED") diagnostics.outgoingStats.stalledFrames++;
    else diagnostics.outgoingStats.frozenFrames++;

    if (outSyncState === "ON_TIME") diagnostics.outgoingStats.onTimeFrames++;
    else if (outSyncState === "LATE") diagnostics.outgoingStats.lateFrames++;
    else diagnostics.outgoingStats.aheadFrames++;

    if (outMotionState === "STALLED" && diagnostics.outgoingStats.firstStalledFrame === null) {
      diagnostics.outgoingStats.firstStalledFrame = diagnostics.diagnosticFrameCount;
    }
    if (outMotionState === "FROZEN" && diagnostics.outgoingStats.firstFrozenFrame === null) {
      diagnostics.outgoingStats.firstFrozenFrame = diagnostics.diagnosticFrameCount;
    }
    if (outSourceType === "OFFSCREEN" && diagnostics.outgoingStats.firstOffscreenFrame === null) {
      diagnostics.outgoingStats.firstOffscreenFrame = diagnostics.diagnosticFrameCount;
    }

    const inCurrentTime = inVideo?.currentTime ?? 0;
    const inPrevTime = prevIncomingTimeRef.current;
    const inAdvanced = inCurrentTime - inPrevTime > DIAG_EPSILON;
    const inExpectedMediaTime =
      expectedIncomingTime ??
      (at.incoming ? computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMs) / 1000 : 0);
    const inMediaErrorSec = inCurrentTime - inExpectedMediaTime;

    let inMotionState: MotionState;
    if (inAdvanced) {
      inMotionState = "ADVANCING";
      inStallCountRef.current = 0;
    } else {
      inStallCountRef.current++;
      inMotionState = inStallCountRef.current > DIAG_STALL_THRESHOLD ? "FROZEN" : "STALLED";
    }

    let inSyncState: SyncState;
    if (Math.abs(inMediaErrorSec) < frameDurationSec) inSyncState = "ON_TIME";
    else if (inMediaErrorSec > 0) inSyncState = "AHEAD";
    else inSyncState = "LATE";

    if (inMotionState === "ADVANCING") diagnostics.incomingStats.advancingFrames++;
    else if (inMotionState === "STALLED") diagnostics.incomingStats.stalledFrames++;
    else diagnostics.incomingStats.frozenFrames++;

    if (inSyncState === "ON_TIME") diagnostics.incomingStats.onTimeFrames++;
    else if (inSyncState === "LATE") diagnostics.incomingStats.lateFrames++;
    else diagnostics.incomingStats.aheadFrames++;

    if (inMotionState === "STALLED" && diagnostics.incomingStats.firstStalledFrame === null) {
      diagnostics.incomingStats.firstStalledFrame = diagnostics.diagnosticFrameCount;
    }
    if (inMotionState === "FROZEN" && diagnostics.incomingStats.firstFrozenFrame === null) {
      diagnostics.incomingStats.firstFrozenFrame = diagnostics.diagnosticFrameCount;
    }
    if (inSourceType === "OFFSCREEN" && diagnostics.incomingStats.firstOffscreenFrame === null) {
      diagnostics.incomingStats.firstOffscreenFrame = diagnostics.diagnosticFrameCount;
    }

    prevOutgoingTimeRef.current = outCurrentTime;
    prevIncomingTimeRef.current = inCurrentTime;
    prevTimelineTimeRef.current = currentTimelineSec;
  }

  return { elementA, elementB, outSourceType, inSourceType, domA, domB };
}
