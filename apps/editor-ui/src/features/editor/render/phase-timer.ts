/**
 * Per-frame CPU phase timing for the cached playback pipeline.
 * Active only at FULL verbosity level (~8-12% overhead).
 *
 * Instrumented phases:
 *   1. cacheLookup     — segment cache query
 *   2. playheadDispatch — engine store dispatch
 *   3. boundaryCheck   — segment boundary detection
 *   4. videoSeek       — any video seek operation
 *
 * Added for the Fix 6 playback matrix (measure first, then optimise):
 *   5. frameUpload     — getting the decoded frame into the GPU texture
 *   6. effectChain     — the multi-pass WebGL effect chain (draw calls)
 *   7. present         — the compositor hand-off for the rendered frame
 *   8. projectClone    — cloning the editor state the render path consumes
 *
 * The last four exist because the playback-lag report implicates them and
 * nothing had ever measured them. They are taps only: registering a phase
 * does not change what runs, and at a verbosity below FULL `start()` returns
 * a no-op closure.
 *
 * Usage:
 *   import { phaseTimer } from "./phase-timer";
 *   const end = phaseTimer.start("cacheLookup");
 *   // ... do cache lookup ...
 *   end();
 */

import { diagnostics, DiagLevel, getDiagLevel, updateSnapshotData } from "./diagnostics";
import type { PhaseTimingSnapshot } from "./diagnostics";

// ─────────────────────────────────────────────────────────────
// CONSTANTS
// ─────────────────────────────────────────────────────────────

const WINDOW_SIZE = 120;
const LOG_INTERVAL_MS = 2000;
const SPIKE_MULTIPLIER = 5;

// ─────────────────────────────────────────────────────────────
// PHASE STATE
// ─────────────────────────────────────────────────────────────

type PhaseName =
  | "cacheLookup"
  | "playheadDispatch"
  | "boundaryCheck"
  | "videoSeek"
  // Fix 6 additions — the playback path below the effect chain.
  | "frameUpload"
  | "effectChain"
  | "present"
  | "projectClone";

/**
 * Phases that participate in the per-frame budget. The Fix 6 phases describe
 * the GPU-side frame cost and the state-clone cost; the original four describe
 * the CPU scheduler. Keeping the list explicit stops a new tap from silently
 * joining the spike alerts before its baseline is meaningful.
 */
const FRAME_BUDGET_PHASES: readonly PhaseName[] = [
  "cacheLookup",
  "playheadDispatch",
  "boundaryCheck",
  "videoSeek",
  "frameUpload",
  "effectChain",
  "present",
  "projectClone",
];

interface PhaseState {
  name: PhaseName;
  durations: number[];
  p50: number;
  p95: number;
  max: number;
  baselineP95: number; // baseline for spike detection
}

const phases = new Map<PhaseName, PhaseState>();

function getOrCreatePhase(name: PhaseName): PhaseState {
  if (!phases.has(name)) {
    phases.set(name, {
      name,
      durations: [],
      p50: 0,
      p95: 0,
      max: 0,
      baselineP95: 0,
    });
  }
  return phases.get(name)!;
}

// ─────────────────────────────────────────────────────────────
// PERCENTILE CALCULATION
// ─────────────────────────────────────────────────────────────

function computePercentiles(values: number[]): { p50: number; p95: number; max: number } {
  if (values.length === 0) return { p50: 0, p95: 0, max: 0 };
  const sorted = [...values].sort((a, b) => a - b);
  return {
    p50: sorted[Math.floor(sorted.length * 0.5)] ?? 0,
    p95: sorted[Math.floor(sorted.length * 0.95)] ?? 0,
    max: sorted[sorted.length - 1] ?? 0,
  };
}

// ─────────────────────────────────────────────────────────────
// PUBLIC API
// ─────────────────────────────────────────────────────────────

/**
 * Start timing a phase. Returns a function that records the duration.
 */
function start(phaseName: PhaseName): () => number {
  if (getDiagLevel() < DiagLevel.FULL) {
    // Return no-op at lower levels
    return () => 0;
  }

  const startTime = performance.now();

  return (endTime?: number): number => {
    const duration = (endTime ?? performance.now()) - startTime;
    const phase = getOrCreatePhase(phaseName);

    phase.durations.push(duration);
    if (phase.durations.length > WINDOW_SIZE) {
      phase.durations.shift();
    }

    const p = computePercentiles(phase.durations);
    phase.p50 = p.p50;
    phase.p95 = p.p95;
    phase.max = p.max;

    return duration;
  };
}

/**
 * Get aggregated snapshot data for all phases.
 */
function getSnapshotData(): PhaseTimingSnapshot {
  const result: PhaseTimingSnapshot = {
    cacheLookup: { p50: 0, p95: 0, max: 0 },
    playheadDispatch: { p50: 0, p95: 0, max: 0 },
    boundaryCheck: { p50: 0, p95: 0, max: 0 },
    videoSeek: { p50: 0, p95: 0, max: 0 },
  };

  phases.forEach((phase, name) => {
    (result as any)[name] = {
      p50: phase.p50,
      p95: phase.p95,
      max: phase.max,
    };
  });

  return result;
}

// ─────────────────────────────────────────────────────────────
// PERIODIC LOGGING + SPIKE DETECTION
// ─────────────────────────────────────────────────────────────

let logInterval: ReturnType<typeof setInterval> | null = null;

function startPeriodicLogging(): void {
  if (logInterval) return;

  logInterval = setInterval(() => {
    if (getDiagLevel() < DiagLevel.FULL) return;

    const snapshot = getSnapshotData();
    updateSnapshotData({ phaseTiming: snapshot });

    // Log phase stats
    const entries: string[] = [];
    phases.forEach((phase) => {
      entries.push(
        `${phase.name}: p50=${phase.p50.toFixed(1)}ms p95=${phase.p95.toFixed(1)}ms max=${phase.max.toFixed(1)}ms`
      );
    });

    if (entries.length > 0) {
      diagnostics.emit("phase-stats", { phases: entries.join(" | ") });
    }

    // Spike detection
    phases.forEach((phase) => {
      if (phase.baselineP95 === 0) {
        // Set initial baseline after 10 samples
        if (phase.durations.length >= 10) {
          phase.baselineP95 = phase.p95;
        }
        return;
      }

      if (phase.p95 > phase.baselineP95 * SPIKE_MULTIPLIER) {
        diagnostics.emit("phase-spike", {
          phase: phase.name,
          baseline: phase.baselineP95.toFixed(1),
          current: phase.p95.toFixed(1),
          factor: (phase.p95 / phase.baselineP95).toFixed(1),
        });
        // Update baseline to prevent repeated alerts
        phase.baselineP95 = phase.p95;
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

export const phaseTimer = {
  start,
  getSnapshotData,
  startMonitoring,
};
