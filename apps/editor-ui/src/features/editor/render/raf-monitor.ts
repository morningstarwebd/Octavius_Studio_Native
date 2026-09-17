/**
 * render/raf-monitor.ts
 * ─────────────────────────────────────────────────────────────
 * Per-loop frame timing with percentiles (p50/p95/max), not
 * averages. Tracks sliding windows of 120 frames per loop and
 * detects RAF starvation.
 *
 * Monitored loops:
 *   1. cached-playhead  (use-cached-playhead-advance.ts)  — VERBOSE
 *   2. live-playhead    (playhead-context.tsx)            — VERBOSE
 *   3. boundary         (use-segment-cache.ts)            — VERBOSE
 *   4. transition       (webgl-transition-compositor.tsx)  — FULL
 *   5. gpu-wrapper      (gpu-video-wrapper.tsx)            — FULL
 *
 * Usage:
 *   import { rafMonitor } from "./raf-monitor";
 *   const end = rafMonitor.startFrame("cached-playhead");
 *   // ... do frame work ...
 *   end();  // or end(performance.now()) to record a specific end time
 */

import { diagnostics, DiagLevel, getDiagLevel } from "./diagnostics";
import type { LoopMetrics } from "./diagnostics";

// ─────────────────────────────────────────────────────────────
// CONSTANTS
// ─────────────────────────────────────────────────────────────

const WINDOW_SIZE = 120;
const LOG_INTERVAL_MS = 2000;
const STARVATION_THRESHOLD_MS = 200;

// ─────────────────────────────────────────────────────────────
// LOOP STATE
// ─────────────────────────────────────────────────────────────

interface LoopState {
  name: string;
  level: DiagLevel;           // minimum level to activate this loop
  expectedIntervalMs: number; // expected time between frames
  active: boolean;
  lastInvokeTime: number;
  frames: number[];
  totalFrames: number;
  missedFrames: number;
  p50: number;
  p95: number;
  max: number;
  worstSpike: number;
}

const loops = new Map<string, LoopState>();

function getOrCreateLoop(
  name: string,
  level: DiagLevel,
  expectedIntervalMs: number,
): LoopState {
  if (!loops.has(name)) {
    loops.set(name, {
      name,
      level,
      expectedIntervalMs,
      active: false,
      lastInvokeTime: 0,
      frames: [],
      totalFrames: 0,
      missedFrames: 0,
      p50: 0,
      p95: 0,
      max: 0,
      worstSpike: 0,
    });
  }
  return loops.get(name)!;
}

// ─────────────────────────────────────────────────────────────
// PERCENTILE CALCULATION
// ─────────────────────────────────────────────────────────────

function computePercentiles(values: number[]): { p50: number; p95: number; max: number } {
  if (values.length === 0) return { p50: 0, p95: 0, max: 0 };
  const sorted = [...values].sort((a, b) => a - b);
  const p50 = sorted[Math.floor(sorted.length * 0.5)] ?? 0;
  const p95 = sorted[Math.floor(sorted.length * 0.95)] ?? 0;
  const max = sorted[sorted.length - 1] ?? 0;
  return { p50, p95, max };
}

// ─────────────────────────────────────────────────────────────
// PUBLIC API
// ─────────────────────────────────────────────────────────────

/**
 * Start timing a frame for a named loop.
 * Returns a function that, when called, records the frame duration.
 *
 * @param loopName - Name of the loop (e.g., "cached-playhead")
 * @param level - Minimum verbosity level for this loop
 * @param expectedIntervalMs - Expected frame interval (e.g., 33 for 30fps)
 */
function startFrame(
  loopName: string,
  level: DiagLevel = DiagLevel.VERBOSE,
  expectedIntervalMs: number = 33,
): () => number {
  const loop = getOrCreateLoop(loopName, level, expectedIntervalMs);
  const startTime = performance.now();

  loop.active = true;
  loop.lastInvokeTime = startTime;

  return (endTime?: number): number => {
    const duration = (endTime ?? performance.now()) - startTime;

    loop.totalFrames++;

    // Detect missed frames (gaps > 2x expected interval)
    if (loop.frames.length > 0) {
      const lastDuration = loop.frames[loop.frames.length - 1];
      if (duration > loop.expectedIntervalMs * 2) {
        loop.missedFrames++;
      }
    }

    // Add to sliding window
    loop.frames.push(duration);
    if (loop.frames.length > WINDOW_SIZE) {
      loop.frames.shift();
    }

    // Compute percentiles
    const p = computePercentiles(loop.frames);
    loop.p50 = p.p50;
    loop.p95 = p.p95;
    loop.max = p.max;
    if (p.max > loop.worstSpike) loop.worstSpike = p.max;

    return duration;
  };
}

/**
 * Mark a loop as inactive (e.g., when playback stops).
 */
function stopLoop(loopName: string): void {
  const loop = loops.get(loopName);
  if (loop) {
    loop.active = false;
  }
}

/**
 * Get metrics for all loops (for snapshot data).
 */
function getAllMetrics(): Record<string, LoopMetrics> {
  const result: Record<string, LoopMetrics> = {};
  loops.forEach((loop, name) => {
    result[name] = {
      name: loop.name,
      active: loop.active,
      lastInvokeTime: loop.lastInvokeTime,
      frames: [...loop.frames],
      p50: loop.p50,
      p95: loop.p95,
      max: loop.max,
      worstSpike: loop.worstSpike,
      totalFrames: loop.totalFrames,
      missedFrames: loop.missedFrames,
    };
  });
  return result;
}

// ─────────────────────────────────────────────────────────────
// PERIODIC LOGGING + STARVATION DETECTION
// ─────────────────────────────────────────────────────────────

let logInterval: ReturnType<typeof setInterval> | null = null;

function startPeriodicLogging(): void {
  if (logInterval) return;

  logInterval = setInterval(() => {
    if (getDiagLevel() < DiagLevel.VERBOSE) return;

    const now = performance.now();

    // Log RAF stats
    const entries: string[] = [];
    loops.forEach((loop) => {
      if (loop.level > getDiagLevel()) return;
      entries.push(
        `${loop.name}: p50=${loop.p50.toFixed(1)}ms p95=${loop.p95.toFixed(1)}ms max=${loop.max.toFixed(1)}ms missed=${loop.missedFrames}/${loop.totalFrames}`
      );
    });

    if (entries.length > 0) {
      diagnostics.emit("raf-stats", { loops: entries.join(" | ") });
    }

    // Starvation detection
    loops.forEach((loop) => {
      if (!loop.active) return;
      if (loop.level > getDiagLevel()) return;

      const gap = now - loop.lastInvokeTime;
      if (gap > STARVATION_THRESHOLD_MS) {
        diagnostics.emit("raf-starvation", {
          loop: loop.name,
          gap: gap.toFixed(1),
          lastInvoke: (loop.lastInvokeTime / 1000).toFixed(3),
        });
      }
    });
  }, LOG_INTERVAL_MS);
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

export const rafMonitor = {
  startFrame,
  stopLoop,
  getAllMetrics,
  startMonitoring,
};
