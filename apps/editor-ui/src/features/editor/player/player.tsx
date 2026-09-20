/**
 * player/player.tsx — ENGINE-FIRST
 *
 * Reads duration / fps / canvas size from the engine.
 * playerRef is runtime-only and stored in Zustand (not project data).
 * background comes from the root sequence (engine).
 *
 * Playback is driven by ui.isPlaying + ui.playbackRate in the engine
 * store. Both the live Remotion player and the cached <video> fast path
 * are imperatively synced to those values, so a play/pause action
 * from anywhere in the app works the same way regardless of which
 * path is currently active.
 */

import React, { useEffect, useState, useCallback, useMemo, useRef, useLayoutEffect } from "react";
import Composition from "./composition";
import { Player as RemotionPlayer, PlayerRef } from "@remotion/player";
import { useIsBaking } from "../render/preview-cache/bake-playhead-context";
import { useSegmentCache } from "../render/preview-cache/use-segment-cache";
import NativePreviewOverlay from "./native-preview-overlay";
import {
	getNativePreviewDeliveryStats,
	getNativePreviewImage,
	getVisibleNativePreviewImage,
	subscribeNativePreview,
} from "./native-preview";
import { classifyPreviewRaster, recordExecution } from "./native-execution-proof";
import { setSkipLiveRender } from "./playhead-context";
import { useMediaPacing } from "./use-media-pacing";
import { handoffTelemetry, startupTelemetry, resetStartupTelemetry, logStartupSummary, cutReleaseTelemetry, resetCutReleaseTelemetry, notePlayhead, emitLoopStateNow } from "./handoff-telemetry";
import { getClipSourceElement, probeClipSourceDom, canPaintFrame } from "./get-clip-source";
import { trackRaf, untrackRaf, trackRvfc, untrackRvfc } from "./playback-resource-counters";
import { previewCacheSegmentCount } from "../render/preview-cache/manager";
import {
  useEngineSelector,
} from "../engine/engine-provider";
import {
  selectDuration,
  selectFps,
  selectCanvasSize,
  selectRootSequence,
  selectNaturalEndMs,
} from "../engine/selectors";
import { registerPlayerSeek, setPlayerRef } from "../engine/commands";
import { pushPlayheadStore } from "./live-playhead";
import { useEngineDispatch } from "../engine/engine-provider";
import { engineStore, type EditorCommand, EDIT_MUTATION_COMMANDS } from "../engine/engine-core";
import { getEffectDef, type AppliedEffect } from "../data/video-effects";
import { previewAudioMixer } from "../audio/preview-mixer";
import type { SegmentCacheEntry } from "../render/preview-cache/types";
import { useCachedPlayheadAdvance } from "../hooks/use-cached-playhead-advance";
import { dbg, dbgState, dbgOnce, dbgThrottled } from "../utils/debug-logger";
import {
  selectRenderer,
  shouldRunLiveSync,
  type FidelityPolicy,
} from "./renderer-selector";
import { assertSingleWriter, assertPlaybackInvariant } from "../render/preview-cache/playback-invariants";
import { filterActiveClips } from "./filter-active-clips";
import { mediaMonitor } from "../render/media-monitor";
import { diagnostics, setDiagContext, DiagLevel, getDiagLevel } from "../render/diagnostics";
import { transitionDebug, isTransitionDebugEnabled } from "../render/transition-debug";

// Fallback constants - use landscape 16:9
const DEFAULT_WIDTH = 1920;
const DEFAULT_HEIGHT = 1080;
const DEFAULT_FPS = 30;
const DEFAULT_DURATION = 10000;

// Instance ID counter for lifecycle logging
let nextPlayerInstanceId = 1;

/**
 * Build a CSS filter string from a clip's appliedEffects.
 * This applies CSS-only effects (brightness, contrast, saturation, etc.)
 * to the cached video so effects are visible during cached playback.
 * GPU-only effects (Lumetri, WebGL) are skipped — they cannot be
 * applied via CSS.
 */
function buildCachedVideoFilter(clipEffects: AppliedEffect[]): string {
  const GPU_ONLY_EFFECTS = new Set([
    "lumetri-color", "asc-cdl", "color-balance", "tint",
    "extract", "sharpen", "camera-blur", "gaussian-blur",
    "directional-blur", "reduce-interlace-flicker", "unsharp-mask",
  ]);

  const filters: string[] = [];
  const skippedEffects: string[] = [];
  const appliedEffects: string[] = [];

  for (const effect of clipEffects) {
    if (effect.params?.__muted) {
      dbg("effect", `buildCachedVideoFilter: SKIP muted effect`, { kind: effect.kind });
      continue;
    }
    // Skip GPU-only effects that need WebGL
    if (GPU_ONLY_EFFECTS.has(effect.kind)) {
      skippedEffects.push(effect.kind);
      dbg("effect", `buildCachedVideoFilter: SKIP GPU-only effect (lost in cached path!)`, { kind: effect.kind });
      continue;
    }
    const effectDef = getEffectDef(effect.kind);
    if (!effectDef) {
      dbg("effect", `buildCachedVideoFilter: SKIP unknown effect`, { kind: effect.kind });
      continue;
    }
    try {
      const result = effectDef.buildFilter(effect.params || {});
      if (result.filter && result.filter.trim()) {
        filters.push(result.filter.trim());
        appliedEffects.push(effect.kind);
      }
    } catch { /* skip broken effects */ }
  }

  dbg("effect", `buildCachedVideoFilter: result`, {
    appliedCSS: appliedEffects,
    lostGPU: skippedEffects,
    filterString: filters.join(" ") || "(none)",
    totalEffects: clipEffects.length,
  });

  return filters.join(" ");
}

// ── Store-cascade A/B knob (playback-stall investigation, 2026-08-13) ───────
// store:12.2avg/21.1max L:148 shows one SET_PLAYHEAD dispatch costs ~12ms
// across 148 synchronous listeners. At syncLoop's ~30Hz that is ~360ms/sec of
// main-thread store work on a 2-clip timeline — starving the media pipeline
// (media:lag grows 120ms->323ms as a downstream symptom). THIS IS CAUSAL TEST:
// throttle SET_PLAYHEAD so Remotion drives and the store updates ~6-7x/sec.
// flip to 33 to restore old behavior; to a large value to test "only on stop".
// The live Composition frame does NOT depend on these dispatches (it reads
// useLivePlayheadMs()/Remotion), so playback rendering is unaffected — only the
// engine playhead value (ruler, store subscribers) updates in coarse steps.
const PLAYHEAD_SYNC_THROTTLE_MS = 100;

// How long playback-start is deferred after a structural edit commit so the
// edit-driven warm-up can make the freshly-minted clip media ready first.
const EDIT_STABILIZE_MS = 100;

/**
 * Imperatively drives a <video> element that backs a cached segment.
 *  - Plays / pauses when ui.isPlaying flips.
 *  - Adjusts playbackRate when ui.playbackRate changes.
 *  - Seeks the element to match enginePlayheadMs ONLY when drift is
 *    greater than one frame. Inside a frame the video element runs
 *    freely; this keeps it in sync without thrashing the decoder.
 */
const CachedPlaybackDriver: React.FC<{
  videoRef: React.RefObject<HTMLVideoElement | null>;
  isPlaying: boolean;
  playbackRate: number;
  entry: SegmentCacheEntry;
  fps: number;
}> = ({ videoRef, isPlaying, playbackRate, entry, fps }) => {
  const wasPlayingRef = useRef(false);
  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    if (isPlaying) {
      // When transitioning from paused → playing, seek the video to the
      // current engine playhead position first.  Without this, the video
      // resumes from where it was paused (which may be stale, e.g. after
      // a markOut → markIn reset) and the rVFC loop reads the wrong time.
      if (!wasPlayingRef.current) {
        const ph = engineStore.getState().ui?.playheadTime ?? 0;
        const localSec = Math.max(0, (ph - entry.startMs) / 1000);
        dbg("player", `CachedPlaybackDriver: PLAY (was paused) — seeking video to playhead`, {
          playheadMs: ph,
          entryStartMs: entry.startMs,
          localSec: localSec.toFixed(3),
          entryId: entry.id,
        });
        try { v.currentTime = localSec; } catch { /* ignore */ }
      }
      dbg("player", `CachedPlaybackDriver: calling video.play()`, {
        currentTime: v.currentTime.toFixed(3),
        paused: v.paused,
        readyState: v.readyState,
      });
      v.play().catch((e) => {
        dbg("player", `CachedPlaybackDriver: video.play() FAILED`, { error: String(e) });
      });
    } else {
      dbg("player", `CachedPlaybackDriver: PAUSING video`, {
        currentTime: v.currentTime.toFixed(3),
      });
      v.pause();
    }
    wasPlayingRef.current = isPlaying;
  }, [isPlaying, videoRef, entry.startMs]);

  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    dbg("player", `CachedPlaybackDriver: playbackRate changed`, {
      old: v.playbackRate,
      new: playbackRate,
    });
    try {
      v.playbackRate = playbackRate;
    } catch {
      // ignore: the element may not yet be ready
    }
  }, [playbackRate, videoRef]);

  // On entry change, snap the video to the engine playhead's
  // position inside the new segment.
  const playheadMsRef = useRef<number>(0);
  useEffect(() => {
    playheadMsRef.current = engineStore.getState().ui?.playheadTime ?? 0;
    const unsub = engineStore.subscribe(() => {
      playheadMsRef.current = engineStore.getState().ui?.playheadTime ?? 0;
    });
    return unsub;
  }, []);
  const lastEntryIdRef = useRef<string | null>(null);
  const lastPlayheadMsRef = useRef<number>(0);
  useLayoutEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    const localMs = playheadMsRef.current - entry.startMs;
    if (localMs < 0) {
      dbg("player", `CachedPlaybackDriver: entry change, localMs<0, resetting to 0`, {
        entryId: entry.id,
        playheadMs: playheadMsRef.current,
        entryStartMs: entry.startMs,
      });
      try { v.currentTime = 0; } catch { /* ignore */ }
      return;
    }
    // Seek on entry change (new segment loaded)
    const entryChanged = lastEntryIdRef.current !== entry.id;
    if (entryChanged) {
      lastEntryIdRef.current = entry.id;
    }
    // Seek on playhead jump (e.g. markIn/markOut snap, click, etc.)
    // but NOT during normal frame-by-frame advancement.
    // Use frame-accurate threshold (1 frame at current fps).
    const phMs = playheadMsRef.current;
    const frameMs = 1000 / (fps || 30);
    const jumped = Math.abs(phMs - lastPlayheadMsRef.current) > frameMs;
    lastPlayheadMsRef.current = phMs;
    if (entryChanged || jumped) {
      const localSec = localMs / 1000;
      dbg("player", `CachedPlaybackDriver: SEEK video`, {
        reason: entryChanged ? "entry_changed" : `jumped_> ${frameMs.toFixed(1)}ms`,
        entryId: entry.id,
        localSec: localSec.toFixed(3),
        playheadMs: phMs.toFixed(1),
        drift: jumped ? (phMs - lastPlayheadMsRef.current).toFixed(1) : 0,
      });
      try { v.currentTime = localSec; } catch { /* ignore */ }
    }
  }, [entry.id, entry.startMs, videoRef, fps]);

  return null;
};
const SwapCachedVideoSrc: React.FC<{
  videoRef: React.RefObject<HTMLVideoElement | null>;
  url: string;
  autoPlay: boolean;
}> = ({ videoRef, url, autoPlay }) => {
  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    if (v.src !== url) {
      dbg("player", `SwapCachedVideoSrc: swapping src`, {
        oldSrc: v.src ? v.src.substring(0, 80) + "..." : "(none)",
        newSrc: url.substring(0, 80) + "...",
        autoPlay,
      });
      try {
        v.src = url;
        v.load();
        // The HTMLVideoElement `load()` method resets the element to
        // the paused state. The `autoPlay` attribute typically only
        // triggers playback on the FIRST load. After a subsequent
        // `load()` (segment boundary handoff) we have to call
        // `play()` imperatively or the new segment's video sits
        // frozen at frame 0 - the playhead appears to stop exactly
        // at the segment boundary and the next clip is never shown.
        if (autoPlay) {
          v.play().catch((e) => {
            dbg("player", `SwapCachedVideoSrc: play() FAILED after src swap`, { error: String(e) });
          });
        }
      } catch (e) {
        dbg("player", `SwapCachedVideoSrc: src swap FAILED`, { error: String(e) });
      }
    }
  }, [url, videoRef, autoPlay]);
  return null;
};

// Throttle for the native-preview delivery summary emitted from the Fix 7
// report effect (module scope, matching the file's telemetry lets).
let lastDeliverySummaryMs = 0;

const Player = () => {
  const engineDispatch = useEngineDispatch();
  const [hasError, setHasError] = useState(false);

  // Instance ID — stable per mount, avoids Strict Mode noise
  const duration   = useEngineSelector(selectDuration);
  const naturalEndMs = useEngineSelector(selectNaturalEndMs);
  const fps        = useEngineSelector(selectFps);
  const canvasSize = useEngineSelector(selectCanvasSize);
  const sequence   = useEngineSelector(selectRootSequence);
  const isPlaying  = useEngineSelector((s) => s.ui?.isPlaying ?? false);
  const playbackRate = useEngineSelector((s) => s.ui?.playbackRate ?? 1);
  // Reactive playhead: used for audio clip lookup and invariant checks.
  // Updated by the engine store subscription; drives React recomputation
  // naturally instead of sampling via getState() during render.
  const playheadTime = useEngineSelector((s) => s.ui?.playheadTime ?? 0);

  // Log on EVERY render so you can see the player is alive
  dbgThrottled("player", `Player RENDER`, {
    fps,
    canvasSize: canvasSize ? `${canvasSize.width}x${canvasSize.height}` : "none",
    isPlaying,
    playbackRate,
    duration: duration.toFixed(0),
  });

  const computedDuration = naturalEndMs > 0 ? naturalEndMs : (duration > 0 ? duration : DEFAULT_DURATION);

  const safeDuration = useMemo(() => computedDuration, [computedDuration]);
  const safeFps = useMemo(() => fps > 0 ? fps : DEFAULT_FPS, [fps]);
  const safeWidth = useMemo(() => canvasSize?.width > 0 ? canvasSize.width : DEFAULT_WIDTH, [canvasSize?.width]);
  const safeHeight = useMemo(() => canvasSize?.height > 0 ? canvasSize.height : DEFAULT_HEIGHT, [canvasSize?.height]);
  const safeDurationInFrames = useMemo(() => Math.max(1, Math.round((safeDuration / 1000) * safeFps)), [safeDuration, safeFps]);
  const bgColor = useMemo(() => sequence?.background?.value || "#000000" , [sequence?.background?.value]);

  const playerKey = useMemo(() => `${safeWidth}x${safeHeight}@${safeFps}`, [safeWidth, safeHeight, safeFps]);

  const handleError = useCallback((error: Error) => {
    console.error("Video playback error:", error);
    setHasError(true);
  }, []);

  // V2 segment-cache fast path
  const isBaking = useIsBaking();
  const segmentCache = useSegmentCache();
  const cachedVideoRef = useRef<HTMLVideoElement | null>(null);
  const livePlayerRef = useRef<PlayerRef | null>(null);
  const lastEditAtRef = useRef(0);
  // Phase-B: cache-handoff instrumentation (no behavior change)
  const handoffRef = useRef<{
    repickPerf: number;
    repickPlayhead: number;
    boundaryTime: number;
    readyPerf: number;
    readyPlayhead: number;
    skipLiveAtRepick: boolean;
    prevEntryId: string | null;
  }>({ repickPerf: 0, repickPlayhead: 0, boundaryTime: 0, readyPerf: 0, readyPlayhead: 0, skipLiveAtRepick: false, prevEntryId: null });
  const lastLiveFrameRef = useRef<number>(-1);
  // Root-cause snapshot (diagnostic only — never mutates playback/pacing):
  // freeze the cut-handoff telemetry the FIRST time the preview goes black
  // within 250ms of a detected cut. One snapshot per cut.
  const cutRootCauseRef = useRef<{
    lastCutClipId: string | null;
    snapshotTaken: boolean;
  }>({ lastCutClipId: null, snapshotTaken: false });
  // Frame-presentation tracker (diagnostic only): follows the live incoming
  // <video> via requestVideoFrameCallback + getVideoPlaybackQuality to detect
  // "playhead advanced but presented frame did not". No behavior change.
  const framePresRef = useRef<{
    lastEl: HTMLVideoElement | null;
    rvfcHandle: number | null;
    lastMediaTime: number | null;
    lastPresentedFrames: number | null;
    lastTotalFrames: number | null;
    lastPlayhead: number | null;
    lastPresentedAt: number | null;
    frozenClipId: string | null;
    presEmitted: boolean;
    freezeEmitted: boolean;
  }>({
    lastEl: null,
    rvfcHandle: null,
    lastMediaTime: null,
    lastPresentedFrames: null,
    lastTotalFrames: null,
    lastPlayhead: null,
    lastPresentedAt: null,
    frozenClipId: null,
    presEmitted: false,
    freezeEmitted: false,
  });
  const lastMirrorTsRef = useRef(0);
// Hold-frame handoff (Bug B): while true, the cached overlay is kept mounted
// on top even though showCachedLayer flipped false, until the live player has
// actually painted a frame after the handoff seek.
const awaitingLivePaintRef = useRef(false);
const livePaintStreakRef = useRef(0);
const livePaintClipIdRef = useRef<string | null>(null);
// Fix 3 (belt-and-suspenders): tracks whether WE engaged the cached-frame hold
// for a seam hold, so we only clear our own hold and never fight the Bug B hold.
const seamHoldSetByUsRef = useRef(false);
// Snapshot of the cached entry/url at the moment we start a hold, so the
// held overlay always has valid, non-null data even if segmentCache.entry
// clears during the (brief) hold window.
const heldEntryRef = useRef<typeof segmentCache.entry>(null);
const heldUrlRef = useRef<string | null>(null);
  // Gate the cached <video> fast path until the first frame can play.
  // Without this gate the player swaps to the green path as soon as the
  // cache lookup resolves, but the <video> element still has to decode
  // its first frame, which paints as black for ~100-300 ms.  We keep
  // showing the live Remotion path until the cached <video> reports
  // loadeddata / canplay to avoid the black flash.
  const [cachedVideoReady, setCachedVideoReady] = useState(false);
const [holdCachedFrame, setHoldCachedFrame] = useState(false);
// Mirror of holdCachedFrame that is always current inside the rAF loop
// (the loop closure would otherwise capture a stale value). Write through
// both whenever the hold toggles.
const holdCachedFrameRef = useRef(false);
const setHoldCachedFrameSafe = (v: boolean) => {
  holdCachedFrameRef.current = v;
  setHoldCachedFrame(v);
};
  // Track the entry id currently displayed in the <video> element so we
  // can detect segment changes and swap src instead of remounting the
  // element (which would cause a black flash on every segment boundary).
  const lastRenderedEntryIdRef = useRef<string | null>(null);
  useEffect(() => {
    if (segmentCache.entry?.id !== lastRenderedEntryIdRef.current) {
      const prevId = lastRenderedEntryIdRef.current;
      lastRenderedEntryIdRef.current = segmentCache.entry?.id ?? null;
      setCachedVideoReady(false);
      // Phase-B: record the repick (start of a potential handoff gap).
      if (segmentCache.entry) {
        handoffRef.current.prevEntryId = prevId;
        handoffRef.current.repickPerf = performance.now();
        handoffRef.current.repickPlayhead = engineStore.getState().ui?.playheadTime ?? 0;
        handoffRef.current.boundaryTime = segmentCache.entry.startMs;
        handoffRef.current.skipLiveAtRepick = showCachedLayer;
        handoffRef.current.readyPerf = 0;
        handoffRef.current.readyPlayhead = 0;
        dbg("cache", `SEGMENT REPICK`, {
          fromEntryId: prevId,
          toEntryId: segmentCache.entry.id,
          boundaryTime: segmentCache.entry.startMs.toFixed(1),
          repickPlayhead: handoffRef.current.repickPlayhead.toFixed(1),
          repickOffsetMs: (handoffRef.current.repickPlayhead - handoffRef.current.boundaryTime).toFixed(1),
          skipLiveAtRepick: showCachedLayer,
        });
      }
    }
  }, [segmentCache.entry?.id]);

  // Phase-B: called when the new cached <video> finishes decoding its first
  // frame (cachedVideoReady flips true). Closes the handoff gap measurement.
  const recordHandoffReady = useCallback(() => {
    if (handoffRef.current.repickPerf && !handoffRef.current.readyPerf && segmentCache.entry) {
      handoffRef.current.readyPerf = performance.now();
      handoffRef.current.readyPlayhead = engineStore.getState().ui?.playheadTime ?? 0;
      const gapMs = handoffRef.current.readyPerf - handoffRef.current.repickPerf;
      const repickOffsetMs = handoffRef.current.repickPlayhead - handoffRef.current.boundaryTime;
      const readyOffsetMs = handoffRef.current.readyPlayhead - handoffRef.current.boundaryTime;
      dbg("cache", `SEGMENT HANDOFF`, {
        fromEntryId: handoffRef.current.prevEntryId,
        toEntryId: segmentCache.entry.id,
        boundaryTime: handoffRef.current.boundaryTime.toFixed(1),
        repickOffsetMs: repickOffsetMs.toFixed(1),
        readyOffsetMs: readyOffsetMs.toFixed(1),
        handoffGapMs: gapMs.toFixed(1),
        skipLiveAtRepick: handoffRef.current.skipLiveAtRepick,
        suspect: gapMs > 33,
      });
    }
  }, [segmentCache.entry]);

  // Fidelity policy: "draft" uses fast path for text, "high-quality" uses slow.
  // TODO: make this configurable via settings store.
  const fidelity: FidelityPolicy = "draft";

  // Check if the current segment contains text/caption clips.
  const hasTextOrCaption = useMemo(() => {
    if (segmentCache.status !== "green" || !segmentCache.entry) return false;
    const state = engineStore.getState();
    const entry = segmentCache.entry;
    for (const clip of Object.values(state.clips)) {
      if (clip.display.to <= entry.startMs || clip.display.from >= entry.endMs) continue;
      if (clip.type === "text" || clip.type === "caption") return true;
    }
    return false;
  }, [segmentCache.status, segmentCache.entry?.id]);

  // Callback ref for the live Remotion player. We handle a ref of
  // null explicitly so that the engine store's playerRef is cleared
  // when the live player unmounts (this happens when the cache
  // fast-path takes over and vice versa).
  const playerCallbackRef = useCallback((ref: PlayerRef | null) => {
    if (ref) {
      livePlayerRef.current = ref;
      engineDispatch(setPlayerRef(ref));
      registerPlayerSeek((frame: number) => {
        try {
          ref.seekTo(frame);
        } catch (e) {
          console.warn("Player seek error:", e);
        }
      });
    } else {
      livePlayerRef.current = null;
      engineDispatch(setPlayerRef(null));
    }
  }, [engineDispatch]);

  // Drive the engine playhead off the cached <video> currentTime when
  // we are inside a cached segment.  This is what makes the timeline
  // ruler, mini-timeline, and caption placement follow the cached
  // playback in real time.  When the cached path is not active the
  // hook is a no-op because we pass entry=null and the early-return
  // guard inside the effect short-circuits.
  //
  // CRITICAL FIX: pass entry.endMs (the current segment's end) instead
  // of safeDuration (the total project duration).  The boundary
  // detection inside useCachedPlayheadAdvance checks
  // engineMs >= segmentEndMs to know when to dispatch the boundary
  // value and trigger a cache repick.  If we pass the total duration,
  // the boundary never fires at the segment end — the video plays
  // past the segment, the engine playhead overshoots, and the cache
  // repick triggers multiple times with increasing overshoot.
  const segmentEndMs = segmentCache.entry?.endMs ?? safeDuration;
  useCachedPlayheadAdvance(
    cachedVideoRef,
    segmentCache.entry,
    isPlaying && segmentCache.status === "green" && !isBaking && cachedVideoReady,
    segmentEndMs,
  );

  // Compute CSS filter for the cached video from the active clip's effects.
  const cachedVideoFilter = useMemo(() => {
    if (segmentCache.status !== "green" || !segmentCache.entry) return "";
    const state = engineStore.getState();
    const entry = segmentCache.entry;
    const allClips = Object.values(state.clips);
    // Find the first video clip active at the segment's start time.
    const activeClip = allClips.find((c: any) => {
      if (c.type !== "video") return false;
      return entry.startMs >= c.display.from && entry.startMs < c.display.to;
    });
    if (!activeClip) {
      dbg("player", `cachedVideoFilter: no active clip found for segment`, {
        entryId: entry.id,
        startMs: entry.startMs,
      });
      return "";
    }
    const effects = (activeClip as any).appliedEffects as AppliedEffect[] | undefined;
    if (!effects || effects.length === 0) {
      dbg("player", `cachedVideoFilter: active clip has no effects`, { clipId: activeClip.id });
      return "";
    }
    dbg("player", `cachedVideoFilter: computing CSS filter from ${effects.length} effects`, {
      clipId: activeClip.id,
      effectKinds: effects.map((e) => e.kind),
    });
    return buildCachedVideoFilter(effects);
  }, [segmentCache.status, segmentCache.entry?.id]);

  // Check if ANY video clip overlapping the ENTIRE segment range has
  // GPU-only effects that cannot be reproduced via CSS.  Previously this
  // only checked the clip at entry.startMs, so GPU effects starting
  // mid-segment caused a visual jump cut when the player showed the
  // cached video (baked with effect) but the CSS filter omitted it.
  const hasGPUOnlyEffects = useMemo(() => {
    if (segmentCache.status !== "green" || !segmentCache.entry) return false;
    const state = engineStore.getState();
    const entry = segmentCache.entry;
    const allClips = Object.values(state.clips);
    const GPU_ONLY = new Set([
      "lumetri-color", "asc-cdl", "color-balance", "tint",
      "extract", "sharpen", "camera-blur", "gaussian-blur",
      "directional-blur", "reduce-interlace-flicker", "unsharp-mask",
    ]);
    // Check ALL clips overlapping [entry.startMs, entry.endMs),
    // matching the logic in hasEffectsInRange from segment-bake-host.
    for (const clip of allClips) {
      if (clip.type !== "video") continue;
      if ((clip as any).display.to <= entry.startMs || (clip as any).display.from >= entry.endMs) continue;
      const effects = (clip as any).appliedEffects as AppliedEffect[] | undefined;
      if (!effects) continue;
      if (effects.some((e) => GPU_ONLY.has(e.kind) && !e.params?.__muted)) {
        return true;
      }
    }
    return false;
  }, [segmentCache.status, segmentCache.entry?.id]);

  // Compute the audio source for the cached path.  The cached <video>
  // is muted, so we mount a separate <audio> element to keep sound
  // alive during cached playback.
  const cachedAudioSrc = useMemo(() => {
    if (!segmentCache.entry) return null;
    const state = engineStore.getState();
    const entry = segmentCache.entry;
    const allClips = Object.values(state.clips);
    // Use the reactive playhead position instead of entry.startMs
    // so the audio source updates when the playhead crosses into
    // a different clip's region.
    const inWindow = (c: any) =>
      playheadTime >= c.display.from && playheadTime < c.display.to;
    // Prefer the video clip (carries its own audio track); fall back to a
    // standalone audio clip so audio-only media is actually audible.
    const activeClip =
      allClips.find((c: any) => c.type === "video" && inWindow(c)) ??
      allClips.find((c: any) => c.type === "audio" && inWindow(c));
    if (!activeClip) return null;
    return ((activeClip as any).details?.src as string) || null;
  }, [segmentCache.entry?.id, playheadTime]);

  // Deterministic path selection via renderer-selector.
  const rendererPath = selectRenderer(
    segmentCache,
    isBaking,
    hasGPUOnlyEffects,
    cachedVideoReady,
    fidelity,
    hasTextOrCaption,
  );
  const showCachedLayer = rendererPath === "cached";

  // ── Per-clip real-time audio-effect preview ──────────────────────────────
  // Every active audio clip gets its OWN compiled rack (the SAME
  // compileClipEffects() the export renderer uses) and the results are mixed
  // by a master gain — so Voice→Compressor and Music→Reverb are independent,
  // matching the export topology 1:1. The legacy cached <audio> element is
  // muted only while the mixer is actually driving audio (prevents duplicate
  // embedded-audio playback). All failures fall back to native playback.
  useEffect(() => {
    previewAudioMixer.setLegacy(cachedAudioRef.current);

    let cancelled = false;
    const update = () => {
      if (cancelled) return;
      const state = engineStore.getState();
      const clips = Object.values(state.clips) as any[];
      // Read the playhead INSIDE the callback: the effect closure re-runs only
      // on render, so a captured `playheadTime` can be hundreds of ms stale
      // during playback — the mixer's transport classifier then phantom-seeks
      // and rewrites el.currentTime (audio "restarts" while sliders move).
      const freshPlayhead = state.ui?.playheadTime ?? playheadTime;
      previewAudioMixer.update({
        enabled: true,
        clips,
        playheadTime: freshPlayhead,
        isPlaying: state.ui?.isPlaying ?? false,
      });
    };

    update();
    const unsub = engineStore.subscribe(update);
    return () => {
      cancelled = true;
      unsub();
    };
    // cachedAudioSrc is intentionally NOT a dep: the mixer keys off the engine
    // clip set + playhead directly, so it stays correct regardless of which
    // element the legacy path would have chosen.
  }, [showCachedLayer, playheadTime]);

  // Update diagnostic context
  setDiagContext({
    rendererPath,
    segmentId: segmentCache.entry?.id ?? null,
    clipId: (segmentCache.entry as any)?.clipIds?.[0] ?? null,
  });

  // ── React commits/sec metric ────────────────────────────────
  // Counts React commits per second to detect whether the live
  // tree is unnecessarily active during cached playback.
  const commitCountRef = useRef(0);
  const commitLogTimerRef = useRef<ReturnType<typeof setInterval> | null>(null);

  useLayoutEffect(() => {
    commitCountRef.current++;
  });

  useEffect(() => {
    if (getDiagLevel() < DiagLevel.BASIC) return;
    commitLogTimerRef.current = setInterval(() => {
      const commits = commitCountRef.current;
      commitCountRef.current = 0;
      const state = engineStore.getState();
      const clipCount = Object.keys(state.clips).length;
      const trackCount = Object.keys(state.tracks).length;
      const isPlaying = state.ui?.isPlaying ?? false;
      diagnostics.emit("react-commits", {
        commitsPerSec: commits,
        renderer: rendererPath,
        clipCount,
        trackCount,
        isPlaying,
      });
    }, 1000);
    return () => {
      if (commitLogTimerRef.current) {
        clearInterval(commitLogTimerRef.current);
        commitLogTimerRef.current = null;
      }
    };
  }, []);

  // Edit-stabilization gate (media lifecycle fix #3): after a structural edit
  // (split/trim/move/delete/etc.) the touched clips hold brand-new clip ids, so
  // their media elements are fresh. Track the last edit commit; the drive-play
  // effect below briefly defers playback so the edit-driven warm-up has time to
  // make media ready before the playhead moves (a 50-100ms invisible pause is
  // far better than starting against a cold-mount pipeline).
  useEffect(() => {
    const unsub = engineStore.subscribe(
      (_state, command) => {
        if (command && EDIT_MUTATION_COMMANDS.has(command.type)) {
          lastEditAtRef.current = performance.now();
        }
      },
      { skipPlayhead: true },
    );
    return unsub;
  }, []);

  // Drive the live Remotion player from ui.isPlaying + ui.playbackRate.
  // When the cached overlay is active, the live player is always paused
  // — its video pixels are hidden behind the cached <video>, and its
  // audio is replaced by the cached <audio> element.  Keeping it playing
  // wastes decode/GPU cycles on invisible frames.
  const startupArmedRef = useRef(false);
  useEffect(() => {
    const ref = livePlayerRef.current;
    if (!ref) return;
    // Startup-hitch instrumentation: arm only on the rising edge of LIVE
    // playback (isPlaying && not cached), so each press of Play re-measures.
    if (isPlaying && !showCachedLayer && !startupArmedRef.current) {
      startupArmedRef.current = true;
      resetStartupTelemetry();
      startupTelemetry.playPressedAt = performance.now();
      requestAnimationFrame(() => {
        if (startupTelemetry.firstFrameAt == null)
          startupTelemetry.firstFrameAt = performance.now();
      });
      const startMs = performance.now();
      const probe = () => {
        if (startupTelemetry.firstVideoReadyAt != null) return;
        const st = engineStore.getState();
        let ready = false;
        for (const id of Object.keys(st.clips)) {
          const c = st.clips[id];
          if (c.type !== "video") continue;
          const p = probeClipSourceDom(id, "video");
          if (
            p.elementKind === "video" &&
            p.readyState != null &&
            p.readyState >= 3
          ) {
            ready = true;
            break;
          }
        }
        if (ready) {
          startupTelemetry.firstVideoReadyAt = performance.now();
          // First painted frame after media is ready.
          requestAnimationFrame(() => {
            if (startupTelemetry.firstPaintAt == null)
              startupTelemetry.firstPaintAt = performance.now();
            logStartupSummary();
          });
        } else if (performance.now() - startMs < 4000) {
          setTimeout(probe, 40);
        }
      };
      probe();
      // Final summary fallback in case paint isn't observed.
      setTimeout(logStartupSummary, 2500);
    }
    if (!isPlaying) startupArmedRef.current = false;
    if (showCachedLayer) {
      try { ref.pause(); } catch { /* ignore */ }
    } else if (isPlaying) {
      // Defer play past the post-edit stabilization window so a freshly
      // mutated timeline's media is warm before the playhead advances.
      const sinceEdit = performance.now() - lastEditAtRef.current;
      const wait = EDIT_STABILIZE_MS - sinceEdit;
      if (wait > 0) {
        const t = setTimeout(() => {
          try { livePlayerRef.current?.play(); } catch { /* ignore */ }
        }, wait);
        return () => clearTimeout(t);
      }
      try { ref.play(); } catch { /* ignore */ }
    } else {
      try { ref.pause(); } catch { /* ignore */ }
    }
    if (typeof (ref as any).setPlaybackRate === "function") {
      try { (ref as any).setPlaybackRate(playbackRate); } catch { /* ignore */ }
    }
  }, [isPlaying, playbackRate, showCachedLayer]);

  // Option B — playback waits for media readiness (see use-media-pacing).
  // At a boundary, if the incoming video element isn't paint-ready yet, briefly
  // pause the live Player (freezing the outgoing held frame) instead of letting
  // the playhead outrun the media into a 120->323ms divergence. Only acts near
  // boundaries, off the cached path, with grace + hysteresis.
  useMediaPacing(livePlayerRef, isPlaying, showCachedLayer);

  // Gate the live Composition tree's per-frame setTick() re-render.
  // When the cached overlay is active, the live Remotion tree is
  // invisible — forcing React reconciliation at 60fps is pure waste.
  useEffect(() => {
    setSkipLiveRender(showCachedLayer);
    return () => setSkipLiveRender(false);
  }, [showCachedLayer]);

  // CRITICAL: Sync the live Remotion player's internal frame back to
  // the engine store.  Without this, the engine playhead stays frozen
  // at whatever value it had when playback started, because nobody
  // writes to engineStore.ui.playheadTime during live playback.  The
  // Composition tree reads from useLivePlayheadMs() which reads the
  // engine store ref — so a stale engine playhead means stale frames
  // even though Remotion is playing.
  useEffect(() => {
    if (!shouldRunLiveSync(rendererPath, isPlaying)) return;
    const ref = livePlayerRef.current;
    if (!ref) return;
    let raf = 0;
    let lastDispatchedFrame = -1;
    const SYNC_INTERVAL_MS = 1000 / (safeFps || 30);
    let lastSyncTime = 0;
    let lastPlayheadDispatch = 0;
    const finalizePlayhead = () => {
      // On stop, pin the engine playhead to the exact final frame (unconditionally —
      // a same-value dispatch is a reducer no-op, so no listener storm).
      try {
        const frame = (ref as any).getCurrentFrame?.();
        if (typeof frame === "number") {
          pushPlayheadStore((frame / safeFps) * 1000, { force: true });
        }
      } catch { /* ref may not be ready */ }
    };
    const syncLoop = () => {
      const now = performance.now();
      if (now - lastSyncTime < SYNC_INTERVAL_MS) {
        raf = trackRaf(requestAnimationFrame(syncLoop));
        return;
      }
      lastSyncTime = now;
      try {
        const frame = (ref as any).getCurrentFrame?.();
        if (typeof frame === "number" && frame !== lastDispatchedFrame) {
          lastDispatchedFrame = frame;
          // Causal A/B: throttle SET_PLAYHEAD (store cascade) during playback.
          if (now - lastPlayheadDispatch >= PLAYHEAD_SYNC_THROTTLE_MS) {
            lastPlayheadDispatch = now;
            const ms = (frame / safeFps) * 1000;
            pushPlayheadStore(ms);
          }
        }
      } catch { /* ref may not be ready */ }
      raf = trackRaf(requestAnimationFrame(syncLoop));
    };
    raf = requestAnimationFrame(syncLoop);
    return () => {
      untrackRaf(raf);
      cancelAnimationFrame(raf);
      // Finalize playhead when the sync loop tears down (pause/stop).
      if (shouldRunLiveSync(rendererPath, isPlaying)) finalizePlayhead();
    };
  }, [showCachedLayer, isPlaying, safeFps]);

  // Phase-B: EMPTY RENDER WINDOW detector. While playing, sample each frame
  // to determine whether NEITHER the cached layer NOR the live layer is
  // actually producing output — the exact condition that yields a black frame.
  // Distinguishes "cache layer not expected" (cachedExpected=false) from
  // "cache layer expected but failed to paint" (cachedExpected && !cachedPainting).
  useEffect(() => {
    if (!isPlaying) return;
    let raf = 0;
    let lastLog = 0;
    let lastLoopTick = 0;
    const loop = () => {
      const now = performance.now();
      // Large RAF stall (e.g. the ~10.6s gap) — emit a loop-state snapshot so
      // the stall can be correlated with live resource counts (Issue 2).
      if (lastLoopTick !== 0 && now - lastLoopTick > 1000) {
        emitLoopStateNow(false);
      }
      lastLoopTick = now;
      // The cached overlay is the active visual layer when EITHER the cache
      // path is selected OR we are holding the last cached frame through a
      // cached→live handoff seek (Bug B). cachedExpected must reflect this
      // TRUE visibility, not just showCachedLayer, or the HUD misreports the
      // cached layer as absent during a hold.
      const cachedActive = showCachedLayer || holdCachedFrameRef.current;
      const cachedExpected = cachedActive;
      const cv = cachedVideoRef.current;
      const cachedPainting = cachedActive && cachedVideoReady && !!cv && cv.readyState >= 2;
      const f = (livePlayerRef.current as any)?.getCurrentFrame?.();
      const livePainting = typeof f === "number" && f >= 0 && f !== lastLiveFrameRef.current;
      lastLiveFrameRef.current = typeof f === "number" ? f : lastLiveFrameRef.current;
      const liveHasFrame = typeof f === "number" && f >= 0;
      const empty = !cachedPainting && !livePainting;
      // Native Preview owns the pixels: the covered TS/cached layers beneath
      // need no cut sweep, root-cause snapshots or HUD mirrors. Seam-hold and
      // hold-release mechanics below keep running (cheap, stateful); only the
      // diagnostic bulk is suspended, and it resumes on Native OFF.
      const nativeCovered = getVisibleNativePreviewImage() !== null;
      // emptyWindow is authored by composition.tsx (renderedLayerCount===0),
      // which is the reliable signal at a single-frame black. Keep the
      // cached/live paint flags here for the cached-vs-live breakdown.
      handoffTelemetry.cachedExpected = cachedExpected;
      handoffTelemetry.cachedPainting = cachedPainting;
      handoffTelemetry.livePainting = livePainting;
      handoffTelemetry.holdCachedFrame = holdCachedFrameRef.current;
      handoffTelemetry.awaitingLivePaint = awaitingLivePaintRef.current;
      // Fix 3 (belt-and-suspenders): surface the seam hold as the cached-frame
      // hold so the release-until-live-paints path stays engaged and emptyWindow
      // stays false. Only when a cached entry exists to render — at a plain cut
      // (no cached segment) heldEntryRef is null, so this is a no-op and the
      // freeze comes from Fix 1 (paused player) + Fix 4 (outgoing clamp). This
      // never clears the Bug B hold (guarded by awaitingLivePaintRef).
      if (
        handoffTelemetry.cutMediaPacing.holding &&
        heldEntryRef.current != null &&
        !awaitingLivePaintRef.current &&
        !holdCachedFrameRef.current
      ) {
        heldEntryRef.current = segmentCache.entry ?? heldEntryRef.current;
        setHoldCachedFrameSafe(true);
        seamHoldSetByUsRef.current = true;
      } else if (
        seamHoldSetByUsRef.current &&
        !handoffTelemetry.cutMediaPacing.holding &&
        !awaitingLivePaintRef.current
      ) {
        setHoldCachedFrameSafe(false);
        seamHoldSetByUsRef.current = false;
      }
      // Audio witness for the plain-cut handoff: the separate cached <audio>
      // element is paused during the cached→live handoff while the live <video>
      // audio is still held — both silent = the audio "drop" at the cut.
      handoffTelemetry.audioCachedPaused = !!(
        cachedAudioRef.current && cachedAudioRef.current.paused
      );

      // ── Cut detection (shared by root-cause snapshot, HUD terminal mirror,
      // and frame-presentation tracker). Diagnostic only — no behavior change. ──
      const stCut = engineStore.getState();
      const phCut = stCut.ui?.playheadTime ?? 0;
      // Loop-degradation accounting (Issue 2): track playhead to detect wraps.
      notePlayhead(phCut);
      handoffTelemetry.cachedFrameCount = previewCacheSegmentCount();
      // Cut detector: pick the INCOMING (latest-starting) video clip within the
      // window, matching composition's selection (byStart[last] = max display.from
      // among active video clips). Previously this took the FIRST clip in key
      // order within the window, which selected the OUTGOING short clip when it
      // also fell in range — causing detectorMatchesComposition:false and, worse,
      // keying the canPaintFrame handoff gate on the already-decoded outgoing A
      // instead of the incoming B. Using max-from aligns detector, composition,
      // and the gate on a single definition of "incoming clip".
      let nearCut = false;
      let cutClipId: string | null = null;
      let maxFrom = -Infinity;
      for (const id of Object.keys(stCut.clips)) {
        const c = stCut.clips[id];
        if (c.type !== "video") continue;
        const from = (c.display?.from ?? 0) as number;
        const d = phCut - from;
        if (d >= 0 && d <= 250 && from > maxFrom) {
          maxFrom = from;
          cutClipId = id;
          nearCut = true;
        }
      }
      // Remember the live incoming clip id so the cached->live handoff release
      // (below) can gate on canPaintFrame() rather than a guessed timer.
      livePaintClipIdRef.current = cutClipId;

      // ── Root-cause snapshot: freeze cut-handoff telemetry on the FIRST black
      // frame within 250ms of a detected cut. Diagnostic only — no behavior or
      // media-pacing change. One snapshot per cut (snapshotTaken guard).
      // Suspended while the native raster covers the monitor. ──
      if (!nativeCovered) {
        const rc = cutRootCauseRef.current;
        // "Black at the cut" = nothing painting (empty) OR the incoming media
        // is present but not decode-ready (the exact root-cause we are hunting).
        const htProbe = handoffTelemetry;
        const blackAtCut =
          empty ||
          (nearCut &&
            (htProbe.cutIncomingReadyState >= 0 &&
              htProbe.cutIncomingReadyState < 2) ||
            htProbe.cutIncomingSeeking);
        if (nearCut) {
          if (rc.lastCutClipId !== cutClipId) {
            rc.lastCutClipId = cutClipId;
            rc.snapshotTaken = false;
          }
          if (blackAtCut && !rc.snapshotTaken) {
            rc.snapshotTaken = true;
            const ht = handoffTelemetry;
            const idn = ht.cutVidIdentity;
            const inClip = cutClipId ? stCut.clips[cutClipId] : undefined;
            const inFromMs = (inClip?.display?.from ?? 0) as number;
            const liveFrame = (livePlayerRef.current as any)?.getCurrentFrame?.();
            const playheadTime =
              typeof liveFrame === "number" && safeFps > 0
                ? (liveFrame / safeFps) * 1000
                : phCut;
            const inCur = ht.cutIncomingCurrentTimeMs;
            const expectedInMs = Math.max(0, playheadTime - inFromMs);
            const deltaToMedia = inCur == null ? null : inCur - expectedInMs;

            // Decisive DIRECT probe of the ACTUAL incoming clip at this exact
            // bad frame. Bypasses composition's 100ms throttle and the stale
            // cutVidIdentity capture, so we see the true DOM/decoder state at
            // the moment of the glitch. Separates:
            //   Case A: containerExists=false  -> clip not attached/filtered
            //   Case B: elementExists + readyState<2 -> attached, not decoded
            //   Case C: elementExists + readyState>=3 + black -> compositor bug
            const inType = (inClip?.type as string) ?? "video";
            const inProbe = probeClipSourceDom(cutClipId as string, inType);

            // Cut-attachment proof: did the player detector pick the SAME clip
            // the composition layer labeled "incoming"? If not, prior telemetry
            // is measuring the wrong clip.
            const cd = handoffTelemetry.cutDiagnostic;
            const compIncomingId =
              handoffTelemetry.cutVidIdentity?.incomingClipId ?? null;
            const compOutgoingId =
              handoffTelemetry.cutVidIdentity?.outgoingClipId ?? null;
            const inHold =
              cutClipId != null &&
              (cd?.boundaryHoldClipIds ?? []).includes(cutClipId);
            const boundaryReason = inHold
              ? "hold"
              : nearCut && cutClipId != null
                ? "clipStart"
                : "none";
            const clipStartsNearPlayhead = Object.keys(stCut.clips)
              .filter((id) => {
                const f = (stCut.clips[id].display?.from ?? 0) as number;
                return Math.abs(phCut - f) < 300;
              })
              .map((id) => ({
                id,
                from: (stCut.clips[id].display?.from ?? 0) as number,
                type: stCut.clips[id].type,
              }));
            const distanceToPlayheadMs =
              cutClipId != null ? phCut - inFromMs : null;

            const snapshot = {
              sameElement: idn?.sameElement ?? null,
              outgoingVidId: idn?.outgoingVidId ?? null,
              incomingVidId: idn?.incomingVidId ?? null,
              outgoingAgeMs: idn?.outgoingAgeMs ?? null,
              incomingAgeMs: idn?.incomingAgeMs ?? null,
              incomingReadyState: ht.cutIncomingReadyState,
              incomingSeeking: ht.cutIncomingSeeking,
              incomingCurrentTimeMs: ht.cutIncomingCurrentTimeMs,
              incomingPaused: ht.cutIncomingPaused,
              mediaPacingHolding: ht.cutMediaPacing.holding,
              mediaPacingReleasedFailOpen: ht.cutMediaPacing.releasedFailOpen,
              mediaPacingHoldElapsedMs: ht.cutMediaPacing.holdElapsedMs,
              audioCachedPaused: ht.audioCachedPaused,
              audioLivePaused: ht.audioLivePaused,
              audioDropWindow: ht.audioDropWindow,
              timelineTime: phCut,
              playheadTime,
              deltaToMedia,

              // ── Direct probe of the real incoming clip at this exact frame ──
              directProbeClipId: cutClipId,
              directProbeElementKind: inProbe.elementKind,
              directProbeContainerExists: inProbe.containerExists,
              directProbeElementExists: inProbe.elementExists,
              directProbeReadyState: inProbe.readyState,
              directProbeNetworkState: inProbe.networkState,
              directProbeVideoWidth: inProbe.videoWidth,
              directProbeCurrentSrc: inProbe.currentSrc,
              directProbeSeeking: inProbe.seeking,
              directProbePaused: inProbe.paused,
              directProbeEnded: inProbe.ended,
              directProbeCurrentTime: inProbe.currentTime,

              // ── Cut attachment proof (player detector vs composition) ──
              cutClipId,
              cutClipType: inType,
              cutDisplayFrom: inFromMs,
              cutDisplayTo: (inClip?.display?.to ?? 0) as number,
              distanceToPlayheadMs,
              boundaryReason,
              detectorMatchesComposition:
                cutClipId != null && cutClipId === compIncomingId,
              // Three-way identity proof (B2): composition, detector, and the
              // clip the canPaintFrame handoff gate actually waits on must all
              // agree on the incoming clip. Before the fix these diverged
              // (composition=B, detector/gate=A); after, all three should be B.
              compositionIncomingId: compIncomingId,
              detectorIncomingId: cutClipId,
              gateClipId: cutClipId,
              compositionOutgoingId: compOutgoingId,
              compositionBoundaryHoldClipIds: cd?.boundaryHoldClipIds ?? [],
              clipStartsNearPlayhead,
              activeClipIds: cd?.activeClipIds ?? [],
              activeClipCount: ht.activeClipCount,
              totalClips: Object.keys(stCut.clips).length,

              // ── Source-selection smoking-gun fields (handoffTelemetry, the
              // single source of truth — no new telemetry created) ──
              inSourceType: ht.inSourceType,
              outSourceType: ht.outSourceType,
              sourcesReady: ht.sourcesReady,
              domBReady: ht.domBReady,
              domBCurrentTimeMs: ht.domBCurrentTimeMs,
              deltaMs: ht.deltaMs,
              smHasRenderedFirstFrame: ht.smHasRenderedFirstFrame,
              inRenderCount: ht.inRenderCount,
              outRenderCount: ht.outRenderCount,
              firstFrameReason: ht.firstFrameReason,
            };
            // Exactly one grep-able record per cut.
            console.warn("[Cut:ROOT-CAUSE-SNAPSHOT]", snapshot);
          }
        } else {
          rc.lastCutClipId = null;
        }
      }

      // ── Frame-presentation tracker + HUD terminal mirror (diagnostic only) ──
      // Detects "playhead advancing but the presented video frame is not" using
      // requestVideoFrameCallback metadata + getVideoPlaybackQuality on the live
      // incoming <video>, and mirrors the existing HUD state to the terminal so
      // recordings can be correlated frame-by-frame. The mirror reads ONLY the
      // existing handoffTelemetry — no new telemetry/state is created.
      {
        const ht = handoffTelemetry;
        const fp = framePresRef.current;

        // Register requestVideoFrameCallback on the current incoming <video>.
        const inEl =
          nearCut && cutClipId
            ? (getClipSourceElement(cutClipId, "video") as HTMLVideoElement | null)
            : null;
        if (inEl && inEl !== fp.lastEl) {
          if (
            fp.rvfcHandle != null &&
            fp.lastEl &&
            typeof (fp.lastEl as any).cancelVideoFrameCallback === "function"
          ) {
            try {
              untrackRvfc(fp.rvfcHandle);
              (fp.lastEl as any).cancelVideoFrameCallback(fp.rvfcHandle);
            } catch {
              /* ignore */
            }
          }
          fp.lastEl = inEl;
          fp.rvfcHandle = null;
          fp.lastMediaTime = null;
          fp.lastPresentedFrames = null;
          fp.lastPresentedAt = null;
          const onRvfc = (_now: number, meta: any) => {
            fp.lastMediaTime =
              typeof meta?.mediaTime === "number" ? meta.mediaTime : inEl.currentTime;
            fp.lastPresentedFrames =
              typeof meta?.presentedFrames === "number" ? meta.presentedFrames : null;
            fp.lastPresentedAt = performance.now();
            // Cut handoff release timing: first decoded+painted frame of the
            // incoming <video>. NOTE: rVFC proves a frame was DECODED, not that
            // it is VISIBLE in the composition (layering/compositor may differ).
            if (cutReleaseTelemetry.incomingFirstPaintAt == null) {
              cutReleaseTelemetry.incomingFirstPaintAt = fp.lastPresentedAt;
            }
            try {
              fp.rvfcHandle = trackRvfc((inEl as any).requestVideoFrameCallback(onRvfc));
            } catch {
              /* ignore */
            }
          };
          if (typeof (inEl as any).requestVideoFrameCallback === "function") {
            try {
              fp.rvfcHandle = trackRvfc((inEl as any).requestVideoFrameCallback(onRvfc));
            } catch {
              /* ignore */
            }
          }
        } else if (!inEl && fp.rvfcHandle != null) {
          // Tear down the rVFC chain when we are no longer near a cut (or there
          // is no current cut element). Previously it was only cancelled on
          // element change, so once nearCut flipped false the chain kept firing
          // on the old incoming <video> forever — it survived the video
          // lifecycle and accumulated every loop (rvfcActive: 0->55->108 while
          // activeVideoElements->0). This is the dominant playback-degradation
          // cause. Cancelling here lets pending count return to ~0 between cuts.
          if (
            fp.lastEl &&
            typeof (fp.lastEl as any).cancelVideoFrameCallback === "function"
          ) {
            try {
              untrackRvfc(fp.rvfcHandle);
              (fp.lastEl as any).cancelVideoFrameCallback(fp.rvfcHandle);
            } catch {
              /* ignore */
            }
          }
          fp.rvfcHandle = null;
          fp.lastEl = null;
        }

        // Per-cut reset for frozen-detection + freeze-frame guards.
        if (nearCut && fp.frozenClipId !== cutClipId) {
          fp.frozenClipId = cutClipId;
          fp.presEmitted = false;
          fp.freezeEmitted = false;
          // Fresh cut-handoff release trace per cut (covers cuts where the
          // seam hold does not engage as well as those that do).
          resetCutReleaseTelemetry();
        }

        let frozen = false;
        let videoCurrentTime: number | null = null;
        let expectedSourceTime: number | null = null;
        let qualityTotal: number | null = null;
        let qualityDropped: number | null = null;
        let qualityCorrupted: number | null = null;
        if (nearCut && inEl) {
          const quality = typeof inEl.getVideoPlaybackQuality === "function"
            ? inEl.getVideoPlaybackQuality()
            : null;
          qualityTotal = quality?.totalVideoFrames ?? null;
          qualityDropped = quality?.droppedVideoFrames ?? null;
          qualityCorrupted = quality?.corruptedVideoFrames ?? null;
          videoCurrentTime = inEl.currentTime;
          const inFromMs = (cutClipId ? stCut.clips[cutClipId]?.display?.from ?? 0 : 0) as number;
          expectedSourceTime = Math.max(0, phCut - inFromMs);
          const playheadAdvanced =
            fp.lastPlayhead != null &&
            phCut - fp.lastPlayhead > 1000 / Math.max(1, safeFps);
          const presentedAdvanced =
            (fp.lastPresentedFrames != null &&
              qualityTotal != null &&
              qualityTotal > fp.lastPresentedFrames) ||
            (fp.lastMediaTime != null &&
              Math.abs(inEl.currentTime - fp.lastMediaTime) > 1e-3);
          frozen = playheadAdvanced && !presentedAdvanced;
          fp.lastPlayhead = phCut;
          fp.lastTotalFrames = qualityTotal;

          if (frozen && !fp.presEmitted) {
            fp.presEmitted = true;
            // Direct probe fallback: getClipSourceElement() returns null when
            // readyState<2, so it can't tell us whether the element exists at
            // all. probeClipSourceDom reports elementExists even when unready.
            const fpProbe =
              nearCut && cutClipId
                ? probeClipSourceDom(
                    cutClipId,
                    (stCut.clips[cutClipId]?.type as string) ?? "video",
                  )
                : null;
            const snapshot = {
              cutClipId,
              incomingElementExists: fpProbe?.elementExists ?? null,
              incomingContainerExists: fpProbe?.containerExists ?? null,
              incomingReadyState: fpProbe?.readyState ?? null,
              inSourceType: ht.inSourceType,
              sourcesReady: ht.sourcesReady,
              domBReady: ht.domBReady,
              domBCurrentTimeMs: ht.domBCurrentTimeMs,
              deltaMs: ht.deltaMs,
              videoCurrentTime,
              expectedSourceTime,
              mediaTime: fp.lastMediaTime,
              presentedFrames: fp.lastPresentedFrames,
              totalVideoFrames: qualityTotal,
              droppedVideoFrames: qualityDropped,
              corruptedVideoFrames: qualityCorrupted,
              lastPresentedFrameMediaTime: fp.lastMediaTime,
              timeSinceLastPresentedFrame:
                fp.lastPresentedAt != null ? performance.now() - fp.lastPresentedAt : null,
              frameChangedPerPlayheadFrame: false,
              timelineTime: phCut,
            };
            console.warn("[Cut:FRAME-PRESENTATION-SNAPSHOT]", snapshot);
          }
        }

        // Mirror payload: built ONLY from the existing handoffTelemetry so it can
        // never disagree with the on-screen HUD.
        const cutHandoff = {
          outgoingClipId: ht.cutVidIdentity?.outgoingClipId ?? null,
          incomingClipId: ht.cutVidIdentity?.incomingClipId ?? null,
          outgoingVidId: ht.cutVidIdentity?.outgoingVidId ?? null,
          incomingVidId: ht.cutVidIdentity?.incomingVidId ?? null,
          outgoingAgeMs: ht.cutVidIdentity?.outgoingAgeMs ?? null,
          incomingAgeMs: ht.cutVidIdentity?.incomingAgeMs ?? null,
          sameElement: ht.cutVidIdentity?.sameElement ?? null,
          incomingReadyState: ht.cutIncomingReadyState,
          incomingSeeking: ht.cutIncomingSeeking,
          incomingCurrentTimeMs: ht.cutIncomingCurrentTimeMs,
          incomingPaused: ht.cutIncomingPaused,
          mediaPacingHolding: ht.cutMediaPacing.holding,
          mediaPacingReleasedFailOpen: ht.cutMediaPacing.releasedFailOpen,
          mediaPacingHoldElapsedMs: ht.cutMediaPacing.holdElapsedMs,
          audioCachedPaused: ht.audioCachedPaused,
          audioLivePaused: ht.audioLivePaused,
          audioDropWindow: ht.audioDropWindow,
        };
        const playerSync = {
          playheadMs: ht.playheadMs,
          overlapStart: ht.overlapStart,
          overlapEnd: ht.overlapEnd,
          inWebGLOverlap: ht.inWebGLOverlap,
          activeClipCount: ht.activeClipCount,
          renderedLayerCount: ht.renderedLayerCount,
          emptyWindow: ht.emptyWindow,
          compositorReady: ht.compositorReady,
          boundaryFired: ht.boundaryFired,
          boundarySourceMs: ht.boundarySourceMs,
          domBCurrentTimeMs: ht.domBCurrentTimeMs,
          deltaMs: ht.deltaMs,
          domBReady: ht.domBReady,
          outSourceType: ht.outSourceType,
          inSourceType: ht.inSourceType,
          outRenderCount: ht.outRenderCount,
          inRenderCount: ht.inRenderCount,
          smHasRenderedFirstFrame: ht.smHasRenderedFirstFrame,
          sourcesReady: ht.sourcesReady,
          firstFrameReason: ht.firstFrameReason,
          lastRenderResult: ht.lastRenderResult,
          bElementId: ht.bElementId,
          bMountCount: ht.bMountCount,
          cachedExpected: ht.cachedExpected,
          cachedPainting: ht.cachedPainting,
          livePainting: ht.livePainting,
          holdCachedFrame: ht.holdCachedFrame,
          awaitingLivePaint: ht.awaitingLivePaint,
          playbackSyncMax: ht.playbackSyncMax,
          playbackFrameSkip: ht.playbackFrameSkip,
          note: ht.note,
        };
        const mirrorPayload = {
          timestamp: Date.now(),
          playheadTime: phCut,
          cutHandoff,
          playerSync,
        };

        // First black/frozen/glitch frame per cut → full freeze-frame mirror.
        const htProbe2 = handoffTelemetry;
        const blackAtCut2 =
          empty ||
          (nearCut &&
            ((htProbe2.cutIncomingReadyState >= 0 &&
              htProbe2.cutIncomingReadyState < 2) ||
              htProbe2.cutIncomingSeeking));
        const blackOrFrozen = blackAtCut2 || frozen;
        if (blackOrFrozen && !fp.freezeEmitted) {
          fp.freezeEmitted = true;
          console.warn("[HUD:FREEZE-FRAME]", mirrorPayload);
        }

        // Throttled mirror: every frame during a cut, otherwise <=1 / 100ms.
        const emitMirror = nearCut || now - lastMirrorTsRef.current > 100;
        if (emitMirror) {
          lastMirrorTsRef.current = now;
          console.log("[HUD:MIRROR]", mirrorPayload);
        }
      }
      // Bug B hold-frame release: drop the held cached overlay only once the LIVE
      // incoming clip can actually paint a frame (canPaintFrame) — not on a guessed
      // timer. The 2-in-a-row streak avoids releasing on a single transient good
      // frame that could still flash black.
      if (awaitingLivePaintRef.current) {
        const livePaintable =
          liveHasFrame && cutClipId ? canPaintFrame(cutClipId) : liveHasFrame;
        if (livePaintable) {
          livePaintStreakRef.current += 1;
          if (livePaintStreakRef.current >= 2) {
            awaitingLivePaintRef.current = false;
            setHoldCachedFrameSafe(false);
          }
        } else {
          livePaintStreakRef.current = 0;
        }
      }
      // Covered layers must not report an "empty window": the web census is
      // suspended while native owns the pixels (see composition.tsx).
      if (!nativeCovered && empty && now - lastLog > 50) {
        lastLog = now;
        dbg("cache", `EMPTY RENDER WINDOW`, {
          cachedExpected,
          cachedPainting,
          livePainting,
          showCachedLayer,
          cachedVideoReady,
          liveFrame: typeof f === "number" ? f : null,
          skipLiveRender: showCachedLayer,
          handoffGapMs:
            handoffRef.current.readyPerf && handoffRef.current.repickPerf
              ? (handoffRef.current.readyPerf - handoffRef.current.repickPerf).toFixed(1)
              : "n/a",
        });
      }
      raf = trackRaf(requestAnimationFrame(loop));
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  }, [isPlaying, showCachedLayer, cachedVideoReady]);

  // Fix 7 — report which implementation owns the monitor's pixels.
  //
  // The overlay is a pure painter whose only runtime edge is the preview mirror
  // (an invariant enforced by `native-preview-overlay-contract`), so the record
  // belongs here — at the composition site that decides the layer order — and
  // not inside the painter. "A native frame exists" IS the condition the overlay
  // paints on, so this reports the same fact the pixels already show.
  // Observational only: nothing here can change which layer renders.
  useEffect(() => {
    const report = () => {
      // A native frame can be produced and still not contain the user's clip:
      // the renderer SKIPS a media clip whose source it cannot resolve (`blob:`
      // from the old web import is the live case), so the monitor is black while
      // "a native frame was painted" is literally true. The classifier reports
      // that case as `degraded` and names what is missing, so a black monitor is
      // attributable rather than mysterious. See `classifyPreviewRaster`.
      const { path, reason } = classifyPreviewRaster(getNativePreviewImage());
      recordExecution("player.preview-raster", path, reason);
      // 1-sec delivery summary for the lag-fix verification: arrival rate vs
      // paint rate vs coalesced frames. Runs on the (already coalesced)
      // report path, so it adds no per-frame work of its own.
      const nowMs = performance.now();
      if (nowMs - lastDeliverySummaryMs >= 1000) {
        lastDeliverySummaryMs = nowMs;
        const stats = getNativePreviewDeliveryStats();
        diagnostics.emit("native-preview-delivery", {
          arrived: stats.arrived,
          painted: stats.painted,
          coalesced: stats.coalesced,
        });
      }
    };
    report();
    return subscribeNativePreview(report);
  }, []);

  if (hasError) {
    return (
      <div
        style={{
          position: "absolute",
          top: 0, left: 0,
          width: safeWidth,
          height: safeHeight,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          backgroundColor: bgColor,
          color: "#fff",
          fontSize: "14px",
        }}
      >
        Video playback error. Please try a different video format.
      </div>
    );
  }

  // The cached <video> fast path: the <video> element is ALWAYS
  // mounted when showCachedLayer is true, so it can fire loadeddata
  // and flip cachedVideoReady to true.  Before that happens we show
  // the bgColor backdrop (no Remotion mount - that would run the
  // heavy extract effect on every render and tank the framerate).
  // Once the <video> has decoded its first frame we display it and
  // drop the live path entirely.

  // Direct play/pause driver for the cached <video> element.
  // Works even when cachedVideoReady is false (first frame not decoded yet).
  useEffect(() => {
    const v = cachedVideoRef.current;
    if (!v) return;
    if (isPlaying) {
      v.play().catch(() => undefined);
    } else {
      v.pause();
    }
  }, [isPlaying]);

  // Keep the hidden audio element in sync with the cached video.
  // With the overlay architecture the live Remotion player is paused
  // when the cached layer is active, so audio MUST come from this
  // <audio> element during cached playback.
  const cachedAudioRef = useRef<HTMLAudioElement | null>(null);

  // Track the cached video's current position continuously so we can
  // read it during a cached→live handoff (the <video> unmounts when
  // showCachedLayer flips false, so we can't read it in the effect).
  interface CachedVideoPositionSnapshot {
    mediaTime: number;
    updatedAt: number;
    source: "rVFC" | "rAF";
    initialized: boolean;
  }
  const cachedVideoSnapshotRef = useRef<CachedVideoPositionSnapshot>({
    mediaTime: 0,
    updatedAt: 0,
    source: "rAF",
    initialized: false,
  });
  useEffect(() => {
    if (!showCachedLayer) return;
    const v = cachedVideoRef.current;
    if (!v) return;

    // Use requestVideoFrameCallback (rVFC) for frame-accurate position
    // tracking.  Falls back to rAF if rVFC is unavailable.
    let rafHandle: number | null = null;
    let rvfcHandle: number | null = null;

    const rvfc = (v as any).requestVideoFrameCallback;
    if (typeof rvfc === "function") {
      const onFrame = (_now: number, meta: { mediaTime: number }) => {
        cachedVideoSnapshotRef.current = {
          mediaTime: meta.mediaTime,
          updatedAt: performance.now(),
          source: "rVFC",
          initialized: true,
        };
        rvfcHandle = trackRvfc(rvfc.call(v, onFrame));
      };
      rvfcHandle = rvfc.call(v, onFrame);
    } else {
      // rAF fallback: update position every frame
      const tick = () => {
        cachedVideoSnapshotRef.current = {
          mediaTime: v.currentTime,
          updatedAt: performance.now(),
          source: "rAF",
          initialized: true,
        };
        rafHandle = trackRaf(requestAnimationFrame(tick));
      };
      rafHandle = requestAnimationFrame(tick);
    }

    return () => {
      if (rvfcHandle != null && typeof v.cancelVideoFrameCallback === "function") {
        untrackRvfc(rvfcHandle);
        try { v.cancelVideoFrameCallback(rvfcHandle); } catch { /* ignore */ }
      }
      if (rafHandle != null) {
        untrackRaf(rafHandle);
        cancelAnimationFrame(rafHandle);
      }
    };
  }, [showCachedLayer]);

  // Track the last known segment entry so the handoff effect can
  // still seek the live player when segmentCache.entry becomes null
  // (cache goes red at a boundary).
  const lastEntryRef = useRef<SegmentCacheEntry | null>(null);
  useEffect(() => {
    if (segmentCache.entry) {
      lastEntryRef.current = segmentCache.entry;
    }
  }, [segmentCache.entry?.id]);

  // Sync cached <audio> playbackRate with engine.
  useEffect(() => {
    const audio = cachedAudioRef.current;
    if (!audio) return;
    try { audio.playbackRate = playbackRate; } catch { /* ignore */ }
  }, [playbackRate]);

  // Pause the cached <audio> when the user pauses.
  // The handoff effect only fires on showCachedLayer transitions, so
  // without this dedicated effect the audio keeps playing when
  // isPlaying goes false while the cached layer is active.
  useEffect(() => {
    if (isPlaying) return;
    const audio = cachedAudioRef.current;
    if (audio && !audio.paused) {
      dbg("player", `Pausing cached audio (isPlaying=false)`);
      audio.pause();
    }

    // Pause-specific invariant: verify state consistency when
    // playback transitions from playing → paused. This is the
    // exact moment where stale preview frames are most visible.
    const state = engineStore.getState();
    const playheadMs = state.ui?.playheadTime ?? 0;
    const allClips = Object.values(state.clips);
    const transitions = Object.values(state.transitions ?? {});
    // Use filterActiveClips for consistency with the cache path
    // (handles transitions + epsilon tolerance).
    const activeClipIds = filterActiveClips(allClips, transitions, playheadMs).map((c: any) => c.id);
    const videoCurrentTime = cachedVideoRef.current?.currentTime ?? null;

    // Compute composition end: earliest point where all clips end.
    // Used to avoid false "no-active-clips" when playhead is past
    // the end of the composition (normal behavior, not a bug).
    const compositionEnd = allClips.length > 0
      ? Math.max(...allClips.map((c: any) => c.display.to))
      : 0;

    assertPlaybackInvariant({
      rendererPath: showCachedLayer ? "cached" : "live",
      enginePlayhead: playheadMs,
      videoCurrentTime,
      activeClipIds,
      segmentId: segmentCache.entry?.id ?? null,
      compositionHash: (segmentCache.entry as any)?.compositionHash ?? null,
      renderedClipId: activeClipIds[0] ?? null,
      frameNumber: 0,
    }, compositionEnd);
  }, [isPlaying]);

  // Centralized audio handoff between live Remotion tree and cached
  // <audio> element.  This effect is EDGE-TRIGGERED: it only executes
  // on actual transitions between cached and live modes, not on every
  // dependency change while in one mode.
  //
  // Two transitions:
  //   enteringCached (live → cached): capture live position, seek cached audio
  //   leavingCached  (cached → live): capture cached position, seek live player
  //
  // Without edge-triggering, the cached→live branch would re-execute
  // on every segmentCache.entry change during live playback, causing
  // spurious seekTo(0) when the cached video snapshot was never initialized.
  const prevShowCachedLayerRef = useRef(showCachedLayer);

  useEffect(() => {
    const wasCached = prevShowCachedLayerRef.current;
    const nowCached = showCachedLayer;
    prevShowCachedLayerRef.current = nowCached;

    const enteringCached = !wasCached && nowCached;
    const leavingCached = wasCached && !nowCached;

    if (!enteringCached && !leavingCached) return;

    const audio = cachedAudioRef.current;
    const liveRef = livePlayerRef.current;

    if (enteringCached) {
      // ─── live → cached ───────────────────────────────────────
      // Capture the live player's current frame, convert to local
      // time within the cached segment, and seek the cached audio.
      if (liveRef && audio && segmentCache.entry) {
        const frame = (liveRef as any).getCurrentFrame?.();
        const positionMs = (typeof frame === "number" ? frame : 0) / safeFps * 1000;
        const localMs = Math.max(0, positionMs - segmentCache.entry.startMs);
        const localSec = localMs / 1000;
        dbg("player", `Audio handoff: live → cached`, {
          liveFrame: frame,
          positionMs: positionMs.toFixed(1),
          localSec: localSec.toFixed(3),
          entryId: segmentCache.entry.id,
        });
        try { audio.currentTime = localSec; } catch { /* ignore */ }
        if (isPlaying) {
          audio.play().catch(() => undefined);
        }
      }
    }

    if (leavingCached) {
      // ─── cached → live ───────────────────────────────────────
      // Capture the cached video's last-known position, convert to
      // global frame, and seek the live player.  Use
      // lastEntryRef.current when segmentCache.entry is null (cache
      // went red at a boundary — the entry was cleared but we still
      // need the startMs for the position conversion).
      const entry = segmentCache.entry ?? lastEntryRef.current;
      if (liveRef && entry) {
        const snapshot = cachedVideoSnapshotRef.current;

        // Defensive assertion: if the snapshot was never initialized,
        // the cached video never played.  This should almost never
        // fire after the edge-trigger fix.  If it does, there's
        // another lifecycle bug to investigate.
        if (!snapshot.initialized) {
          console.error("[Handoff] Cached snapshot was never initialized — aborting handoff");
          return;
        }

        const positionMs = entry.startMs + snapshot.mediaTime * 1000;
        const frame = Math.round((positionMs / 1000) * safeFps);

        try { liveRef.seekTo(frame); } catch { /* ignore */ }
        // Hold the cached frame on top until the live player has actually
        // painted a frame after this seek. Without this, the cached <video>
        // unmounts (showCachedLayer=false) while the live layer is still
        // seeking -> black frame at the cut (Bug B). The EMPTY rAF loop
        // releases the hold once live reports a valid frame twice in a row.
        heldEntryRef.current = entry;
        heldUrlRef.current = segmentCache.url ?? null;
        setHoldCachedFrameSafe(true);
        awaitingLivePaintRef.current = true;
        livePaintStreakRef.current = 0;
        window.setTimeout(() => {
          if (awaitingLivePaintRef.current) {
            awaitingLivePaintRef.current = false;
            setHoldCachedFrameSafe(false);
            console.warn("[PAINTABILITY TIMEOUT]", {
              note: "cached->live handoff: live never became paintable within dead-source window",
              liveClipId: livePaintClipIdRef.current,
            });
          }
        }, 1000);
      }
      // Pause the cached audio (the imperative effect will play the
      // live player if isPlaying is true).
      if (audio && !audio.paused) {
        audio.pause();
      }
    }
  }, [showCachedLayer, safeFps, segmentCache.entry?.id, segmentCache.entry?.startMs, isPlaying]);

  // Log path switching and attach to active transition trace
  const prevPathRef = useRef<"live" | "cached" | "error">("live");
  const currentPath = hasError ? "error" : rendererPath;
  if (prevPathRef.current !== currentPath) {
    dbg("player", `*** PATH SWITCH ***`, {
      from: prevPathRef.current,
      to: currentPath,
      reason: hasError
        ? "error"
        : showCachedLayer
          ? `segmentCache green (entry=${segmentCache.entry?.id})`
          : `segmentCache not ready (status=${segmentCache.status}, baking=${isBaking})`,
      segmentCacheStatus: segmentCache.status,
      hasUrl: !!segmentCache.url,
      hasEntry: !!segmentCache.entry,
      entryId: segmentCache.entry?.id,
      entryStartMs: segmentCache.entry?.startMs,
      entryEndMs: segmentCache.entry?.endMs,
      hasGPUOnlyEffects,
      isBaking,
      cachedVideoReady,
    });

    // Attach mode switch to active transition trace via timeline lookup
    if (isTransitionDebugEnabled()) {
      const activeTrace = transitionDebug.findByTimelineTime(playheadTime);
      if (activeTrace) {
        transitionDebug.recordEvent(activeTrace.transitionId, "mode-switch", playheadTime, {
          from: prevPathRef.current,
          to: currentPath,
          reason: hasError ? "error" : showCachedLayer ? "cache-green" : "cache-miss",
          segmentId: segmentCache.entry?.id,
        });

        if (showCachedLayer && segmentCache.entry) {
          transitionDebug.recordEvent(activeTrace.transitionId, "cache-ready", playheadTime, {
            segmentId: segmentCache.entry.id,
            startMs: segmentCache.entry.startMs,
            endMs: segmentCache.entry.endMs,
          });
        } else if (!showCachedLayer && prevPathRef.current === "cached") {
          transitionDebug.recordEvent(activeTrace.transitionId, "cache-miss", playheadTime, {
            status: segmentCache.status,
            cachedVideoReady,
          }, "recovered");
        }
      }
    }

    prevPathRef.current = currentPath;
  }

  if (hasError) {
    return (
      <div
        style={{
          position: "absolute",
          top: 0, left: 0,
          width: safeWidth,
          height: safeHeight,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          backgroundColor: bgColor,
          color: "#fff",
          fontSize: "14px",
        }}
      >
        Video playback error. Please try a different video format.
      </div>
    );
  }

  // DEBUG ASSERTION: detect dual playhead writers in development.
  if (process.env.NODE_ENV === "development") {
    assertSingleWriter();
  }

  // OVERLAY ARCHITECTURE:
  // The live Remotion tree is ALWAYS mounted at full opacity so audio,
  // text overlays, and transition logic stay alive.  When the cached
  // path is active, the cached <video> is rendered ON TOP as a raster
  // fast-path.  This eliminates black frames during handoff because the
  // live path is always visible behind the cached overlay.
  return (
    <div
      style={{
        position: "absolute",
        top: 0, left: 0,
        width: safeWidth,
        height: safeHeight,
      }}
    >
      {/* Hidden audio element — always mounted so the ref stays
          stable across showCachedLayer transitions.  When the cached
          layer is active this produces audio (the live Remotion tree
          is paused).  When the live path is active this is silent
          (src is null / paused). */}
      <audio
        ref={cachedAudioRef}
        src={cachedAudioSrc ?? undefined}
        preload="auto"
        style={{ display: "none" }}
      />

      {/* Live Remotion tree — ALWAYS mounted at opacity 1 for
          audio + overlays + transitions.  Never hidden. */}
      <div
        style={{
          position: "absolute",
          inset: 0,
          opacity: 1,
          pointerEvents: showCachedLayer ? "none" : "auto",
        }}
      >
        <RemotionPlayer
          key={playerKey}
          ref={playerCallbackRef}
          component={Composition}
          durationInFrames={safeDurationInFrames}
          compositionWidth={safeWidth}
          compositionHeight={safeHeight}
          className="bg-transparent"
          style={{ width: safeWidth, height: safeHeight }}
          fps={safeFps}
          overflowVisible
          autoPlay={false}
          loop={false}
          acknowledgeRemotionLicense
        />
      </div>

      {/* Cached video overlay — visual pixels only, rendered on top
          when the cache has a valid green entry. */}
      {showCachedLayer || (holdCachedFrame && heldEntryRef.current != null) ? (
        <div
          style={{
            position: "absolute",
            inset: 0,
            backgroundColor: bgColor,
          }}
        >
          <SwapCachedVideoSrc
            videoRef={cachedVideoRef}
            url={segmentCache.url ?? heldUrlRef.current ?? ""}
            autoPlay={isPlaying}
          />
          <video
            ref={cachedVideoRef}
            muted
            playsInline
            preload="auto"
            onLoadedData={() => {
              const v = cachedVideoRef.current;
              dbg("player", `Cached video: onLoadedData`, {
                videoWidth: v?.videoWidth,
                videoHeight: v?.videoHeight,
                duration: v?.duration?.toFixed(2),
                readyState: v?.readyState,
                src: v?.src?.substring(0, 60),
                entryId: segmentCache.entry?.id,
              });
              setCachedVideoReady(true);
              recordHandoffReady();
              mediaMonitor.registerVideo(v!, "cached");
              if (isPlaying) cachedVideoRef.current?.play().catch(() => undefined);
            }}
            onCanPlay={() => {
              const v = cachedVideoRef.current;
              dbg("player", `Cached video: onCanPlay`, {
                readyState: v?.readyState,
                videoWidth: v?.videoWidth,
                videoHeight: v?.videoHeight,
                currentTime: v?.currentTime?.toFixed(3),
                src: v?.src?.substring(0, 60),
              });
              setCachedVideoReady(true);
              recordHandoffReady();
              if (isPlaying) cachedVideoRef.current?.play().catch(() => undefined);
            }}
            onError={(e) => {
              dbg("player", `Cached video: onError`, {
                error: String(e),
                src: cachedVideoRef.current?.src?.substring(0, 60),
                entryId: segmentCache.entry?.id,
              });
              setCachedVideoReady(false);
            }}
            onWaiting={() => {
              dbg("player", `Cached video: onWaiting (buffering)`, {
                readyState: cachedVideoRef.current?.readyState,
                currentTime: cachedVideoRef.current?.currentTime?.toFixed(3),
              });
            }}
            onPlaying={() => {
              dbg("player", `Cached video: onPlaying`, {
                currentTime: cachedVideoRef.current?.currentTime?.toFixed(3),
                readyState: cachedVideoRef.current?.readyState,
              });
            }}
            onSeeked={() => {
              dbg("player", `Cached video: onSeeked`, {
                currentTime: cachedVideoRef.current?.currentTime?.toFixed(3),
              });
            }}
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              objectFit: "cover",
              filter: cachedVideoFilter || undefined,
              opacity: cachedVideoReady ? 1 : 0,
              transition: "opacity 80ms linear",
              pointerEvents: "none",
            }}
          />
          <CachedPlaybackDriver
            videoRef={cachedVideoRef}
            isPlaying={isPlaying}
            playbackRate={playbackRate}
            entry={segmentCache.entry ?? heldEntryRef.current!}
            fps={safeFps}
          />
        </div>
      ) : null}

      {/* Native preview overlay — GATE 1.3 consumer. The Rust render loop's
          PNG, painted above both the live tree and the cached video. It is the
          topmost raster because it comes from the authoritative pipeline; when
          the shell is not streaming it renders NOTHING, so the two paths above
          are untouched and the web build is unaffected (I.6). */}
      <NativePreviewOverlay />
    </div>
  );
};

export default Player;

