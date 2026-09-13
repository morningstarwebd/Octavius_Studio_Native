/**
 * render/media-monitor.ts
 * ─────────────────────────────────────────────────────────────
 * Video/audio decode quality metrics, rVFC diagnostics,
 * playhead delta tracking, object URL lifecycle tracking,
 * and active media element counting.
 *
 * Usage:
 *   import { mediaMonitor } from "./media-monitor";
 *   mediaMonitor.registerVideo(videoElement, "cached");
 *   mediaMonitor.trackObjectUrl("url-123", "seg_abc", "created");
 */

import { diagnostics, DiagLevel, getDiagLevel, updateSnapshotData } from "./diagnostics";
import type { VideoMetrics, RvfcMetrics } from "./diagnostics";

// ─────────────────────────────────────────────────────────────
// VIDEO METRICS
// ─────────────────────────────────────────────────────────────

interface RegisteredVideo {
  video: HTMLVideoElement;
  label: string;
  metricsListener: (() => void) | null;
  errorListener: ((e: Event) => void) | null;
}

const registeredVideos = new Map<string, RegisteredVideo>();

function collectVideoMetrics(video: HTMLVideoElement, label: string): VideoMetrics {
  const quality = typeof video.getVideoPlaybackQuality === "function"
    ? video.getVideoPlaybackQuality()
    : { droppedVideoFrames: 0, corruptedVideoFrames: 0, totalVideoFrames: 0 };

  const error = video.error;

  return {
    currentTime: video.currentTime,
    readyState: video.readyState,
    networkState: video.networkState,
    paused: video.paused,
    ended: video.ended,
    playbackRate: video.playbackRate,
    droppedFrames: quality.droppedVideoFrames ?? 0,
    corruptedFrames: quality.corruptedVideoFrames ?? 0,
    totalFrames: quality.totalVideoFrames ?? 0,
    bufferedEnd: video.buffered.length > 0 ? video.buffered.end(video.buffered.length - 1) : 0,
    seekableEnd: video.seekable.length > 0 ? video.seekable.end(video.seekable.length - 1) : 0,
    error: error ? `Code ${error.code}: ${error.message}` : null,
    timestamp: performance.now(),
  };
}

// ─────────────────────────────────────────────────────────────
// rVFC (requestVideoFrameCallback) DIAGNOSTICS
// ─────────────────────────────────────────────────────────────

interface RvfcState {
  active: boolean;
  lastCallbackTime: number;
  callbackTimes: number[];
  lastMediaTime: number;
  lastPresentedFrames: number;
  lastExpectedDisplayTime: number;
  lastProcessingDuration: number;
}

const rvfcStates = new Map<string, RvfcState>();

function trackRvfc(
  label: string,
  mediaTime: number,
  presentedFrames: number,
  expectedDisplayTime: number,
  processingDuration: number,
): void {
  const now = performance.now();
  let state = rvfcStates.get(label);
  if (!state) {
    state = {
      active: true,
      lastCallbackTime: now,
      callbackTimes: [],
      lastMediaTime: 0,
      lastPresentedFrames: 0,
      lastExpectedDisplayTime: 0,
      lastProcessingDuration: 0,
    };
    rvfcStates.set(label, state);
  }

  state.active = true;
  state.lastCallbackTime = now;
  state.callbackTimes.push(now);
  if (state.callbackTimes.length > 120) state.callbackTimes.shift();
  state.lastMediaTime = mediaTime;
  state.lastPresentedFrames = presentedFrames;
  state.lastExpectedDisplayTime = expectedDisplayTime;
  state.lastProcessingDuration = processingDuration;
}

function getRvfcMetrics(label: string): RvfcMetrics | null {
  const state = rvfcStates.get(label);
  if (!state) return null;

  const now = performance.now();
  const callbackRate = state.callbackTimes.length > 1
    ? (state.callbackTimes.length - 1) / ((state.callbackTimes[state.callbackTimes.length - 1] - state.callbackTimes[0]) / 1000)
    : 0;

  return {
    active: state.active && (now - state.lastCallbackTime) < 500,
    lastCallbackTime: state.lastCallbackTime,
    callbackRate,
    processingDuration: state.lastProcessingDuration,
    mediaTime: state.lastMediaTime,
    presentedFrames: state.lastPresentedFrames,
    expectedDisplayTime: state.lastExpectedDisplayTime,
  };
}

// ─────────────────────────────────────────────────────────────
// rVFC STARVATION DETECTION
// ─────────────────────────────────────────────────────────────

function checkRvfcStarvation(): void {
  if (getDiagLevel() < DiagLevel.VERBOSE) return;
  const now = performance.now();

  rvfcStates.forEach((state, label) => {
    if (!state.active) return;
    const gap = now - state.lastCallbackTime;
    if (gap > 200) {
      diagnostics.emit("rvfc-starvation", {
        label,
        gap: gap.toFixed(1),
        lastCallback: (state.lastCallbackTime / 1000).toFixed(3),
      });
      state.active = false;
    }
  });
}

// ─────────────────────────────────────────────────────────────
// PLAYHEAD DELTA TRACKING
// ─────────────────────────────────────────────────────────────

let consecutiveDrift = 0;
const DRIFT_THRESHOLD_MS = 200;
const DRIFT_CONSECUTIVE_REQUIRED = 3;

export function checkPlayheadDelta(engineMs: number, videoMs: number): void {
  if (getDiagLevel() < DiagLevel.VERBOSE) return;

  const delta = Math.abs(engineMs - videoMs);

  if (delta > DRIFT_THRESHOLD_MS) {
    consecutiveDrift++;
    if (consecutiveDrift >= DRIFT_CONSECUTIVE_REQUIRED) {
      diagnostics.emit("playhead-drift", {
        engineMs: engineMs.toFixed(1),
        videoMs: videoMs.toFixed(1),
        delta: delta.toFixed(1),
        consecutive: consecutiveDrift,
      });
    }
  } else {
    consecutiveDrift = 0;
  }

  updateSnapshotData({
    playhead: {
      engineMs,
      videoMs,
      deltaMs: delta,
      driftStatus: consecutiveDrift >= DRIFT_CONSECUTIVE_REQUIRED ? "DRIFTING" : "NORMAL",
    },
  });
}

// ─────────────────────────────────────────────────────────────
// OBJECT URL LIFECYCLE TRACKING
// ─────────────────────────────────────────────────────────────

interface ObjectUrlEvent {
  id: string;
  event: "created" | "attached" | "playing" | "revoked" | "released";
  segmentId: string;
  timestamp: number;
}

const objectUrlEvents: ObjectUrlEvent[] = [];
const MAX_URL_EVENTS = 50;

function trackObjectUrlEvent(
  id: string,
  event: ObjectUrlEvent["event"],
  segmentId: string,
): void {
  const entry: ObjectUrlEvent = {
    id,
    event,
    segmentId,
    timestamp: performance.now(),
  };
  objectUrlEvents.push(entry);
  if (objectUrlEvents.length > MAX_URL_EVENTS) {
    objectUrlEvents.shift();
  }

  diagnostics.emit("object-url", { id, event, segmentId });
}

// ─────────────────────────────────────────────────────────────
// REGISTER / UNREGISTER VIDEO
// ─────────────────────────────────────────────────────────────

function registerVideo(video: HTMLVideoElement, label: string): void {
  if (registeredVideos.has(label)) return;

  const metricsListener = () => {
    if (getDiagLevel() < DiagLevel.VERBOSE) return;
    const metrics = collectVideoMetrics(video, label);
    updateSnapshotData({ videoState: metrics });
  };

  const errorListener = (e: Event) => {
    const error = video.error;
    diagnostics.emit("video-error", {
      label,
      error: error ? `Code ${error.code}: ${error.message}` : "unknown",
      readyState: video.readyState,
    });
  };

  video.addEventListener("playing", metricsListener);
  video.addEventListener("error", errorListener);

  registeredVideos.set(label, { video, label, metricsListener, errorListener });
}

function unregisterVideo(label: string): void {
  const reg = registeredVideos.get(label);
  if (!reg) return;

  if (reg.metricsListener) reg.video.removeEventListener("playing", reg.metricsListener);
  if (reg.errorListener) reg.video.removeEventListener("error", reg.errorListener);
  registeredVideos.delete(label);
}

// ─────────────────────────────────────────────────────────────
// PERIODIC LOGGING
// ─────────────────────────────────────────────────────────────

let logInterval: ReturnType<typeof setInterval> | null = null;

function startPeriodicLogging(): void {
  if (logInterval) return;

  logInterval = setInterval(() => {
    if (getDiagLevel() < DiagLevel.VERBOSE) return;

    // Log video metrics for all registered videos
    registeredVideos.forEach((reg, label) => {
      const metrics = collectVideoMetrics(reg.video, label);
      updateSnapshotData({ videoState: metrics });

      diagnostics.emit("video-metrics", {
        label,
        dropped: metrics.droppedFrames,
        corrupted: metrics.corruptedFrames,
        readyState: metrics.readyState,
        buffered: metrics.bufferedEnd.toFixed(1),
        error: metrics.error,
      });
    });

    // rVFC starvation check
    checkRvfcStarvation();

    // Log rVFC stats
    rvfcStates.forEach((state, label) => {
      if (state.callbackTimes.length > 1) {
        const rate = (state.callbackTimes.length - 1) /
          ((state.callbackTimes[state.callbackTimes.length - 1] - state.callbackTimes[0]) / 1000);
        diagnostics.emit("rvfc-metrics", {
          label,
          rate: rate.toFixed(1),
          processing: state.lastProcessingDuration.toFixed(1),
        });
      }
    });

    // Active media element count
    if (typeof document !== "undefined") {
      diagnostics.emit("media-count", {
        videos: document.querySelectorAll("video").length,
        audios: document.querySelectorAll("audio").length,
      });
    }
  }, 2000);
}

// ─────────────────────────────────────────────────────────────
// SNAPSHOT DATA PROVIDER
// ─────────────────────────────────────────────────────────────

function getSnapshotData() {
  const rvfc: Record<string, RvfcMetrics | null> = {};
  rvfcStates.forEach((_, label) => {
    rvfc[label] = getRvfcMetrics(label);
  });

  return {
    videoState: registeredVideos.size > 0
      ? collectVideoMetrics(Array.from(registeredVideos.values())[0].video, "primary")
      : null,
    rvfc,
    objectUrlEvents: [...objectUrlEvents],
  };
}

// ─────────────────────────────────────────────────────────────
// INIT
// ─────────────────────────────────────────────────────────────

let initialized = false;

function startMonitoring(): void {
  if (initialized) return;
  initialized = true;
  startPeriodicLogging();
}

// ─────────────────────────────────────────────────────────────
// EXPORTED OBJECT
// ─────────────────────────────────────────────────────────────

export const mediaMonitor = {
  registerVideo,
  unregisterVideo,
  trackRvfc,
  trackObjectUrl: trackObjectUrlEvent,
  checkPlayheadDelta,
  getSnapshotData,
  startMonitoring,
};
