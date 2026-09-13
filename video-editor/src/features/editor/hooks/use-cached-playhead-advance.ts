"use client";

/**
 * hooks/use-cached-playhead-advance.ts
 *
 * When the V2 cached-segment fast path is active, the cached <video>
 * element is the source of truth for which frame is currently being
 * shown. The engine playhead, however, is what the rest of the editor
 * (timeline ruler, mini-timeline, captions, segment selector) reads.
 * This hook runs a single loop that reads the cached video's
 * currentTime, converts it to a timeline millisecond value, and
 * dispatches setPlayhead().
 *
 * Sync strategy:
 *   - When requestVideoFrameCallback (rVFC) is available (Chrome /
 *     Edge / Safari) we use it.  rVFC fires EXACTLY when the
 *     browser presents a new decoded frame, so the engine playhead
 *     stays in lockstep with the on-screen pixels.  No throttle
 *     needed; we run as fast as the decoder.
 *   - Otherwise we fall back to a throttled rAF loop (~60 Hz).
 *
 * - Only runs when isPlaying is true.
 * - Skips updates when the video element is missing or not ready.
 * - Pauses itself automatically when the playhead leaves the
 *   currently-active segment.
 *
 * Segment handoff:
 *   When the video plays past the end of the current segment, we
 *   dispatch entry.endMs (NOT a clamped value) so the engine
 *   playhead crosses the segment boundary.  This triggers
 *   useSegmentCache to pick the next segment, which causes the
 *   Player to swap the <video> src.  The CachedPlaybackDriver
 *   seeks the new <video> to the right position.  This hook's
 *   effect then re-runs with the new entry and resumes normal
 *   playback.
 *
 * CRITICAL: the rVFC handle is stored in a LOCAL variable, not a
 * shared ref.  Previously rvfcRef was shared between the old and
 * new effects when the entry changed: the new effect would set
 * rvfcRef.current to the new handle, then the old effect's cleanup
 * would read rvfcRef.current and cancel the NEW handle - killing
 * the new effect's rVFC loop and leaving the playhead frozen.
 */
import { useEffect } from "react";
import { engineStore } from "../engine/engine-core";
import { trackRaf, untrackRaf, trackRvfc, untrackRvfc } from "../player/playback-resource-counters";
import { pushLivePlayhead } from "../player/live-playhead";
import type { SegmentCacheEntry } from "../render/preview-cache/types";
import { dbg, tickFrame } from "../utils/debug-logger";
import {
  getBoundaryState,
  setActiveWriter,
} from "../render/preview-cache/playback-coordinator";
import { assertPlayhead } from "../render/preview-cache/playback-invariants";
import { diagnostics, DiagLevel, getDiagLevel } from "../render/diagnostics";
import { rafMonitor } from "../render/raf-monitor";
import { mediaMonitor } from "../render/media-monitor";
import { phaseTimer } from "../render/phase-timer";
import { transitionDebug, isTransitionDebugEnabled } from "../render/transition-debug";

interface VideoFrameCallbackMetadata {
  presentationTime: number;
  expectedDisplayTime: number;
  width: number;
  height: number;
  mediaTime: number;
  presentedFrames: number;
  processingDuration?: number;
}

export function useCachedPlayheadAdvance(
  videoRef: React.RefObject<HTMLVideoElement | null>,
  entry: SegmentCacheEntry | null,
  isPlaying: boolean,
  segmentEndMs: number,
) {
  useEffect(() => {
    if (!isPlaying || !entry) {
      dbg("ph", `useCachedPlayheadAdvance: NOT running`, {
        reason: !isPlaying ? "not playing" : "no entry",
        entryId: entry?.id,
      });
      return;
    }
    const v = videoRef.current;
    if (!v) {
      dbg("ph", `useCachedPlayheadAdvance: NOT running — no video ref`);
      return;
    }

    // Register as the active playhead writer for this mode.
    setActiveWriter("cached-playhead");

    dbg("ph", `useCachedPlayheadAdvance: STARTING loop`, {
      entryId: entry.id,
      entryStartMs: entry.startMs,
      entryEndMs: entry.endMs,
      segmentEndMs,
      videoSrc: v.src?.substring(0, 60) + "...",
      videoReadyState: v.readyState,
      videoPaused: v.paused,
      videoCurrentTime: v.currentTime?.toFixed(3),
    });

    let lastDispatchTime = 0;
    const FALLBACK_THROTTLE_MS = 16;
    let lastDispatchedValue = -1;
    let cancelled = false;
    // Local handle for the current rVFC callback.  Stored in a
    // closure variable (not a ref) so the cleanup function always
    // cancels the correct handle, even if a new effect run has
    // started in between.
    let rvfcHandle: number | null = null;
    let rafHandle: number | null = null;
    // Hold the entry in a ref so the effect body always sees the
    // freshest segment even though our deps are now primitive
    // (entry.id, entry.startMs, entry.endMs) - this prevents the
    // effect cleanup+re-run cycle from firing on every render of
    // Player (which happens at 60 Hz during playback because
    // useBakePlayhead subscribes to ui.playheadTime).
    const entryRef = { current: entry };
    let tickCount = 0;

    const dispatchPlayhead = (video: HTMLVideoElement): boolean => {
      const cur = entryRef.current;
      if (!cur) return false;
      const localMs = (video.currentTime ?? 0) * 1000;
      const engineMs = cur.startMs + localMs;
      if (engineMs >= segmentEndMs) {
        const { nextSegmentReady } = getBoundaryState();

        if (!nextSegmentReady) {
          // Hold at boundary; do not let playback run into black frames.
          dbg("ph", `HOLDING at boundary — next segment not ready`, {
            engineMs: engineMs.toFixed(1),
            segmentEndMs,
            entryId: cur.id,
          });
          if (isTransitionDebugEnabled()) {
            const activeTrace = transitionDebug.findByTimelineTime(engineMs);
            if (activeTrace) {
              transitionDebug.recordEvent(activeTrace.transitionId, "boundary-hold", engineMs, {
                segmentEndMs,
                entryId: cur.id,
              }, "recovered");
            }
          }
          if (lastDispatchedValue !== segmentEndMs) {
            lastDispatchedValue = segmentEndMs;
            pushLivePlayhead(segmentEndMs, { force: true });
            assertPlayhead(segmentEndMs, cur.startMs, cur.endMs);
          }
          return true; // keep loop alive, don't advance
        }

        // Safe to cross.
        dbg("ph", `SEGMENT BOUNDARY — next ready, crossing`, {
          engineMs: engineMs.toFixed(1),
          segmentEndMs,
          entryId: cur.id,
        });
        if (isTransitionDebugEnabled()) {
          const activeTrace = transitionDebug.findByTimelineTime(engineMs);
          if (activeTrace) {
            transitionDebug.recordEvent(activeTrace.transitionId, "boundary-cross", engineMs, {
              segmentEndMs,
              entryId: cur.id,
            });
          }
        }
        if (lastDispatchedValue !== segmentEndMs) {
          lastDispatchedValue = segmentEndMs;
          pushLivePlayhead(segmentEndMs, { force: true });
          assertPlayhead(segmentEndMs, cur.startMs, cur.endMs);
        }
        return true;
      }

      // --- Mark In / Mark Out boundary loop ---
      // Read the latest markIn/markOut from the store every tick so
      // we always have current values even if the user changes them.
      const ui = engineStore.getState().ui;
      const markInMs = ui?.markIn ?? null;
      const markOutMs = ui?.markOut ?? null;

      if (markOutMs != null && engineMs >= markOutMs) {
        // Video reached markOut.  Seek the video element to markIn
        // and dispatch markIn as the playhead — both atomically so
        // the video and engine stay in sync.  Keep playing (loop).
        if (markInMs != null) {
          const markInLocalSec = Math.max(0, (markInMs - cur.startMs) / 1000);
          dbg("ph", `MARK OUT HIT — looping to markIn`, {
            markOutMs,
            markInMs,
            engineMs: engineMs.toFixed(1),
            seekTo: markInLocalSec.toFixed(3),
            entryId: cur.id,
          });
          try { video.currentTime = markInLocalSec; } catch { /* ignore */ }
          const now = performance.now();
          if (lastDispatchedValue !== markInMs && now - lastDispatchTime >= FALLBACK_THROTTLE_MS) {
            lastDispatchTime = now;
            lastDispatchedValue = markInMs;
            pushLivePlayhead(markInMs, { force: true });
            dbg("ph", `DISPATCH markInMs`, {
              value: markInMs,
              entryId: cur.id,
              reason: "markOut_loop",
            });
          }
        }
        // Keep the loop running — video loops within the mark range.
        return true;
      }

      // When the video has played past the end of this segment,
      // dispatch cur.endMs (NOT a clamped value) so the engine
      // playhead crosses the boundary.  This triggers
      // useSegmentCache to pick the next segment.
      const dispatchValue = engineMs >= cur.endMs
        ? cur.endMs
        : engineMs;
      const now = performance.now();
      if (lastDispatchedValue !== Math.round(dispatchValue) && now - lastDispatchTime >= FALLBACK_THROTTLE_MS) {
        lastDispatchTime = now;
        lastDispatchedValue = Math.round(dispatchValue);
        pushLivePlayhead(dispatchValue);
        assertPlayhead(dispatchValue, cur.startMs, cur.endMs);

        tickCount++;
        // Throttled log — every 30 ticks (~0.5s at 30fps)
        if (tickCount % 30 === 1) {
          const drift = Math.abs(dispatchValue - (video.currentTime ?? 0) * 1000 - cur.startMs);
          dbg("ph", `Playhead dispatch`, {
            tick: tickCount,
            engineMs: dispatchValue.toFixed(1),
            localMs: localMs.toFixed(1),
            entryId: cur.id,
            entryStartMs: cur.startMs,
            entryEndMs: cur.endMs,
            videoCurrentTime: video.currentTime?.toFixed(3),
            drift: drift.toFixed(1) + "ms",
            percentThroughSegment: (((dispatchValue - cur.startMs) / (cur.endMs - cur.startMs)) * 100).toFixed(1) + "%",
          });
        }

        // Increment the global frame counter for cross-category correlation
        tickFrame();
      }
      return true;
    };

    const rvfc = (v as unknown as {
      requestVideoFrameCallback?: (
        cb: (now: number, meta: VideoFrameCallbackMetadata) => void,
      ) => number;
      cancelVideoFrameCallback?: (h: number) => void;
    }).requestVideoFrameCallback;

    if (typeof rvfc === "function") {
      dbg("ph", `Using requestVideoFrameCallback (rVFC) path`);
      const frameEnd = rafMonitor.startFrame("cached-playhead", DiagLevel.VERBOSE, 33);
      const onFrame = (_now: number, meta: VideoFrameCallbackMetadata) => {
        if (cancelled) return;
        const phaseEnd = phaseTimer.start("cacheLookup");
        const cont = dispatchPlayhead(v);
        phaseEnd();
        // Track rVFC metrics
        if (getDiagLevel() >= DiagLevel.VERBOSE) {
          mediaMonitor.trackRvfc(
            "cached-playhead",
            meta.mediaTime,
            meta.presentedFrames,
            meta.expectedDisplayTime,
            meta.processingDuration ?? 0,
          );
          // Playhead delta check
          const engineMs = (entryRef.current?.startMs ?? 0) + (v.currentTime ?? 0) * 1000;
          mediaMonitor.checkPlayheadDelta(engineMs, v.currentTime * 1000);
        }
        frameEnd();
        if (!cont) return;
        rvfcHandle = trackRvfc(rvfc.call(v, onFrame));
      };
      rvfcHandle = rvfc.call(v, onFrame);
      return () => {
        cancelled = true;
        setActiveWriter("none");
        const handle = rvfcHandle;
        rvfcHandle = null;
        if (handle != null && v) {
          untrackRvfc(handle);
          try {
            (v as unknown as { cancelVideoFrameCallback?: (h: number) => void })
              .cancelVideoFrameCallback?.(handle);
          } catch {
            /* ignore */
          }
        }
        dbg("ph", `rVFC loop STOPPED`, { ticks: tickCount });
      };
    }

    dbg("ph", `Using rAF fallback path (no rVFC)`);
    const frameEnd = rafMonitor.startFrame("cached-playhead", DiagLevel.VERBOSE, 33);
    const tick = () => {
      if (cancelled) return;
      const vv = videoRef.current;
      if (!vv) {
        rafHandle = trackRaf(requestAnimationFrame(tick));
        return;
      }
      if (vv.paused && vv.readyState < 2) {
        rafHandle = trackRaf(requestAnimationFrame(tick));
        return;
      }
      const cont = dispatchPlayhead(vv);
      frameEnd();
      if (!cont) return;
      rafHandle = requestAnimationFrame(tick);
    };
    rafHandle = requestAnimationFrame(tick);
    return () => {
      cancelled = true;
      setActiveWriter("none");
      if (rafHandle != null) {
        untrackRaf(rafHandle);
        cancelAnimationFrame(rafHandle);
      }
      rafHandle = null;
      dbg("ph", `rAF loop STOPPED`, { ticks: tickCount });
    };
  }, [isPlaying, entry?.id, entry?.startMs, entry?.endMs, videoRef, segmentEndMs]);
}
