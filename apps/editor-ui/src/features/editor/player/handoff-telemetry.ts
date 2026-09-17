// handoff-telemetry.ts
//
// Shared, module-level telemetry for the transition handoff HUD.
// Written by composition.tsx (player/overlap state) and
// webgl-transition-compositor.tsx (per-frame boundary values), and read by
// HandoffTelemetryHUD. This replaces console-log chasing: the values are
// visible in a single screenshot of the on-screen overlay.
//
// The two most important fields are bElementId / bMountCount: if the DOM B
// <video> element is REMOUNTED at the handoff, its identity changes and the
// mount counter increments — direct proof of a "B restarts" cause.

// Keep structurally identical to SourceType in webgl-transition-compositor.tsx.
type SourceType = "DOM" | "OFFSCREEN" | "BLACK" | "NONE";

import type { ClipSourceProbe } from "./get-clip-source";
import { videoMountRegistrySize } from "./get-clip-source";
import { incomingPreloadCount } from "./incoming-preload";
import {
  getRvfcActive,
  getRafActive,
  getStoreListeners,
} from "./playback-resource-counters";

export interface HandoffTelemetryState {
  active: boolean;
  playheadMs: number;
  overlapStart: number;
  overlapEnd: number;
  inWebGLOverlap: boolean;
  compositorReady: boolean;
  boundaryFired: boolean;
  boundarySourceMs: number;
  domBCurrentTimeMs: number | null;
  deltaMs: number | null;
  domBReady: boolean;
  bElementId: number;
  bMountCount: number;
  note: string;
  // Phase-3: render-pipeline latency signals
  sourcesReady: boolean;
  outSourceType: SourceType;
  inSourceType: SourceType;
  smHasRenderedFirstFrame: boolean | null;
  outRenderCount: number;
  inRenderCount: number;
  lastRenderResult: string;
  firstFrameReason: string;
  // Phase-3b: active-clip / render-window detection (plain-cut black frame)
  activeClipCount: number;
  renderedLayerCount: number;
  emptyWindow: boolean;
  cachedExpected: boolean;
  cachedPainting: boolean;
  livePainting: boolean;
  // Phase-3b hold-frame handoff (Bug B): whether the cached overlay is being
  // held on top through a cached→live seek, and whether we are waiting for the
  // live player to confirm a painted frame before releasing the hold.
  holdCachedFrame: boolean;
  awaitingLivePaint: boolean;
  // Plain-cut blackout diagnostic: raw DOM state of the outgoing/incoming
  // clips at the black frame. `elementExists=false` => outgoing was unmounted
  // (Case A); `elementExists=true` with readyState>=2 but still black => the
  // element survived but Remotion blanks past endAt (Case B).
  cutDiagnostic: {
    timeMs: string;
    frame: number;
    boundaryHoldClipIds: string[];
    activeClipIds: string[];
    renderedClipIds: string[];
    outgoing: ClipSourceProbe | null;
    incoming: ClipSourceProbe | null;
  } | null;
  // Playback-time synchronization (Bug B follow-up): during continuous
  // playback (stepping is clean), does each media element track the playhead?
  // maxDesync = max |video.currentTime - expectedSourceTime| over non-hold
  // clips (incoming). frameSkip = last observed per-render frame advance > 1.5.
  playbackSyncMax: number;
  playbackFrameSkip: number | null;
  playbackFrameDouble: number;
  // Plain-cut media-handoff instrumentation: the decisive capture at the first
  // bad frame after a cut. Answers "new media element mounted but not ready?"
  // via element identity + age, readyState, seeking, and an independent audio
  // witness (audioDropWindow).
  cutVidIdentity: {
    outgoingClipId: string;
    outgoingVidId: number | null;
    outgoingAgeMs: number | null;
    incomingClipId: string;
    incomingVidId: number | null;
    incomingAgeMs: number | null;
    sameElement: boolean;
  } | null;
  cutIncomingReadyState: number;
  cutIncomingSeeking: boolean;
  cutIncomingCurrentTimeMs: number | null;
  cutIncomingVideoWidth: number;
  cutIncomingPaused: boolean;
  cutMediaPacing: { holding: boolean; releasedFailOpen: boolean; holdElapsedMs: number };
  audioCachedPaused: boolean | null;
  audioLivePaused: boolean | null;
  audioDropWindow: boolean;
  // Loop-degradation leak accounting (Issue 2: playback worsens over repeated
  // loops). Written by composition.tsx / player.tsx each frame; read by the
  // [Playback:LOOP-STATE] snapshot in notePlayhead().
  mediaMaxLag: number;
  boundaryHoldCount: number;
  cachedFrameCount: number;
  // Phase-3 clamp diagnostics: how many pin-seeks the outgoing boundary-hold
  // actually issued (should be 0 or 1 per hold, never a growing storm) and
  // whether the element is currently mid-seek.
  clampSeekCount: number;
  clampSeekingNow: boolean;
}

export const handoffTelemetry: HandoffTelemetryState = {
  active: false,
  playheadMs: 0,
  overlapStart: 0,
  overlapEnd: 0,
  inWebGLOverlap: false,
  compositorReady: false,
  boundaryFired: false,
  boundarySourceMs: 0,
  domBCurrentTimeMs: null,
  deltaMs: null,
  domBReady: false,
  bElementId: 0,
  bMountCount: 0,
  note: "",
  sourcesReady: false,
  outSourceType: "NONE",
  inSourceType: "NONE",
  smHasRenderedFirstFrame: null,
  outRenderCount: 0,
  inRenderCount: 0,
  lastRenderResult: "n/a",
  firstFrameReason: "n/a",
  activeClipCount: 0,
  renderedLayerCount: 0,
  emptyWindow: false,
  cachedExpected: false,
  cachedPainting: false,
  livePainting: false,
  holdCachedFrame: false,
  awaitingLivePaint: false,
  cutDiagnostic: null,
  playbackSyncMax: 0,
  playbackFrameSkip: null,
  playbackFrameDouble: 0,
  cutVidIdentity: null,
  cutIncomingReadyState: -1,
  cutIncomingSeeking: false,
  cutIncomingCurrentTimeMs: null,
  cutIncomingVideoWidth: 0,
  cutIncomingPaused: false,
  cutMediaPacing: { holding: false, releasedFailOpen: false, holdElapsedMs: 0 },
  audioCachedPaused: null,
  audioLivePaused: null,
  audioDropWindow: false,
  mediaMaxLag: 0,
  boundaryHoldCount: 0,
  cachedFrameCount: 0,
  clampSeekCount: 0,
  clampSeekingNow: false,
};

let bElementRef: Element | null = null;
let bMountCounter = 0;
let bElementIdCounter = 0;

// Call every frame with the resolved DOM B element. When the element identity
// changes (React remounts the <video>), the id and mount counter increment.
export function noteDomBElement(el: Element | null): void {
  if (el !== bElementRef) {
    bElementRef = el;
    bMountCounter += 1;
    bElementIdCounter += 1;
    handoffTelemetry.bElementId = bElementIdCounter;
    handoffTelemetry.bMountCount = bMountCounter;
  }
}

// Reset identity tracking when a new transition begins (called on compositor
// mount) so bMountCount starts at 1 for the current transition.
export function resetDomBTracking(): void {
  bElementRef = null;
  bMountCounter = 0;
  bElementIdCounter = 0;
  handoffTelemetry.bElementId = 0;
  handoffTelemetry.bMountCount = 0;
}

// ---------------------------------------------------------------------------
// Startup playback telemetry (startup-hitch investigation, 2026-08-14).
//
// Two independent pause systems can delay playback from the timeline start:
//   1. Play-start gate   (use-media-pacing.ts) — waits up to
//      PLAY_START_MAX_WAIT_MS for the active clip's media to be ready.
//   2. Seam hold         (use-media-pacing.ts) — pauses at a clip boundary
//      until the incoming preload is ready.
//
// At the timeline start (display.from = 0) there is NO outgoing clip, so a seam
// hold there is a false trigger. This telemetry disambiguates which system
// actually delayed startup, and whether the seam hold fired at from = 0.
// ---------------------------------------------------------------------------

export type StartupHoldReason = "none" | "seamHold" | "playStartGate" | "both";

export const startupTelemetry = {
  playPressedAt: null as number | null,
  firstFrameAt: null as number | null,
  firstVideoReadyAt: null as number | null,
  firstPaintAt: null as number | null,
  firstSeamHoldAt: null as number | null,
  firstSeamHoldClipId: null as string | null,
  firstSeamHoldFrom: null as number | null,
  firstSeamHoldPreloadReady: null as number | null,
  seamHoldAtFrom0: false,
  firstFailOpenAt: null as number | null,
  startupHoldReason: "none" as StartupHoldReason,
  loggedAt: null as number | null,
};

// Combine a hold-system into the running startupHoldReason (none -> X, X -> X,
// different -> both). Used by both the seam hold and play-start gate.
export function markStartupHold(which: "seamHold" | "playStartGate"): void {
  const cur = startupTelemetry.startupHoldReason;
  if (cur === "none") startupTelemetry.startupHoldReason = which;
  else if (cur !== which) startupTelemetry.startupHoldReason = "both";
}

// Emit the [Playback:STARTUP] summary exactly once, after enough data has
// accumulated. Called from a 2s timer (player.tsx) and on key events.
export function logStartupSummary(): void {
  if (startupTelemetry.loggedAt != null) return;
  startupTelemetry.loggedAt = performance.now();
  console.warn("[Playback:STARTUP]", {
    playPressedAt: startupTelemetry.playPressedAt,
    firstFrameAt: startupTelemetry.firstFrameAt,
    firstVideoReadyAt: startupTelemetry.firstVideoReadyAt,
    firstPaintAt: startupTelemetry.firstPaintAt,
    firstSeamHoldAt: startupTelemetry.firstSeamHoldAt,
    firstSeamHoldClipId: startupTelemetry.firstSeamHoldClipId,
    firstSeamHoldFrom: startupTelemetry.firstSeamHoldFrom,
    seamHoldAtFrom0: startupTelemetry.seamHoldAtFrom0,
    firstFailOpenAt: startupTelemetry.firstFailOpenAt,
    startupHoldReason: startupTelemetry.startupHoldReason,
  });
}

// Reset per playback session so each press of Play re-measures startup.
export function resetStartupTelemetry(): void {
  startupTelemetry.playPressedAt = null;
  startupTelemetry.firstFrameAt = null;
  startupTelemetry.firstVideoReadyAt = null;
  startupTelemetry.firstPaintAt = null;
  startupTelemetry.firstSeamHoldAt = null;
  startupTelemetry.firstSeamHoldClipId = null;
  startupTelemetry.firstSeamHoldFrom = null;
  startupTelemetry.firstSeamHoldPreloadReady = null;
  startupTelemetry.seamHoldAtFrom0 = false;
  startupTelemetry.firstFailOpenAt = null;
  startupTelemetry.startupHoldReason = "none";
  startupTelemetry.loggedAt = null;
}

// ---------------------------------------------------------------------------
// Cut handoff release timing (lingering-last-frame investigation, 2026-08-14).
//
// Disambiguates whether the outgoing clip's last frame lingers AFTER the
// incoming is already painting (Case A — the fixed boundary-hold clamp is held
// too long) or whether the incoming simply hadn't painted yet (Case B —
// the hold is protective). rVFC "incomingFirstPaintAt" proves a frame was
// DECODED, not that it is VISIBLE in the composition — the guarded Phase 2
// release must also confirm the incoming layer is actively renderable.
// ---------------------------------------------------------------------------

export const cutReleaseTelemetry = {
  holdReleasedAt: null as number | null,
  incomingReadyAt: null as number | null,
  incomingFirstPaintAt: null as number | null,
  outgoingClampReleasedAt: null as number | null,
  loggedAt: null as number | null,
};

// Reset per cut (called on seam-hold engage) so each cut yields a fresh trace.
export function resetCutReleaseTelemetry(): void {
  cutReleaseTelemetry.holdReleasedAt = null;
  cutReleaseTelemetry.incomingReadyAt = null;
  cutReleaseTelemetry.incomingFirstPaintAt = null;
  cutReleaseTelemetry.outgoingClampReleasedAt = null;
  cutReleaseTelemetry.loggedAt = null;
}

export function logCutRelease(): void {
  if (cutReleaseTelemetry.loggedAt != null) return;
  cutReleaseTelemetry.loggedAt = performance.now();
  const t = cutReleaseTelemetry;
  console.warn("[Cut:SEAM-RELEASE]", {
    holdReleasedAt: t.holdReleasedAt,
    incomingReadyAt: t.incomingReadyAt,
    incomingFirstPaintAt: t.incomingFirstPaintAt,
    outgoingClampReleasedAt: t.outgoingClampReleasedAt,
    incomingFirstPaintDeltaMs:
      t.incomingFirstPaintAt != null && t.holdReleasedAt != null
        ? +(t.incomingFirstPaintAt - t.holdReleasedAt).toFixed(1)
        : null,
    outgoingClampDeltaMs:
      t.outgoingClampReleasedAt != null && t.holdReleasedAt != null
        ? +(t.outgoingClampReleasedAt - t.holdReleasedAt).toFixed(1)
        : null,
  });
}

// ---------------------------------------------------------------------------
// Loop-to-loop resource accounting (Issue 2: playback degrades over repeated
// loops). notePlayhead() is called every frame from the main sync loop in
// player.tsx. When the playhead wraps back (large backwards jump), it emits a
// single [Playback:LOOP-STATE] snapshot so the metrics can be diffed across
// loops to prove (or rule out) accumulation of video elements, preloads, rVFC
// callbacks, rAF loops, store listeners, or sync state.
// ---------------------------------------------------------------------------

let _loopPrevPlayheadMs = -1;
let _loopPlayCount = 0;
let _loopLastWrapAt = 0;
let _loopLastEmitAt = 0;

function emitLoopState(playCount: number, periodic: boolean): void {
  const vids =
    typeof document !== "undefined"
      ? Array.from(document.querySelectorAll("video"))
      : [];
  const mounted = vids.length;
  const active = vids.filter((v) => !(v as HTMLVideoElement).paused).length;
  const preload = incomingPreloadCount();
  console.warn("[Playback:LOOP-STATE]", {
    playCount,
    periodic,
    playheadMs: Math.round(_loopPrevPlayheadMs < 0 ? 0 : _loopPrevPlayheadMs),
    activeVideoElements: active,
    mountedVideoElements: mounted,
    preloadVideoElements: preload,
    boundaryHoldClipIdsSize: handoffTelemetry.boundaryHoldCount,
    rvfcActive: getRvfcActive(),
    rafActive: getRafActive(),
    storeListeners: getStoreListeners(),
    mediaLagMs: handoffTelemetry.mediaMaxLag,
    heldRef: handoffTelemetry.cutMediaPacing.holding,
    holdDurationMs: Math.round(handoffTelemetry.cutMediaPacing.holdElapsedMs),
    cachedFrameEntries: handoffTelemetry.cachedFrameCount,
    renderedLayerCount: handoffTelemetry.renderedLayerCount,
    videoRegistrySize: videoMountRegistrySize(),
    incomingPreloadRegistrySize: preload,
  });
}

export function notePlayhead(ms: number): void {
  const prev = _loopPrevPlayheadMs;
  _loopPrevPlayheadMs = ms;
  const now = performance.now();
  // Baseline snapshot on first call so we always have a loop-1 reference even
  // if no wrap is detected in the captured session.
  if (prev === -1) {
    emitLoopState(_loopPlayCount, false);
    _loopLastEmitAt = now;
    _loopLastWrapAt = now;
    return;
  }
  // Periodic emission every 5s so resource state is captured continuously
  // during playback (Issue 2), independent of wrap detection.
  if (now - _loopLastEmitAt >= 5000) {
    _loopLastEmitAt = now;
    emitLoopState(_loopPlayCount, true);
  }
  // Wrap = playhead dropped by more than half (loop restart / markIn→markOut).
  // Time-floor avoids double-emitting the same wrap across consecutive frames.
  if (
    prev > 500 &&
    ms < prev * 0.5 &&
    now - _loopLastWrapAt > 500
  ) {
    _loopLastWrapAt = now;
    _loopPlayCount += 1;
    emitLoopState(_loopPlayCount, false);
  }
}

// Emit a snapshot on demand (e.g. when a large RAF stall is observed) so a
// stall can be correlated with live resource counts.
export function emitLoopStateNow(periodic = false): void {
  emitLoopState(_loopPlayCount, periodic);
}
