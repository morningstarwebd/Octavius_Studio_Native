/**
 * debug-logger.ts
 *
 * Structured debug logging for the video editor rendering pipeline.
 * Every log entry is tagged with a category and timestamp so you can
 * correlate events across the full pipeline in the browser console.
 *
 * Usage:
 *   import { dbg } from "../utils/debug-logger";
 *   dbg("player", "Switching to cached path", { entryId, url });
 *
 * Filter in DevTools console:
 *   [VideoDebug]        — shows all logs
 *   [VideoDebug:player] — player path switching
 *   [VideoDebug:cache]  — segment cache status
 *   [VideoDebug:ph]     — playhead advancement
 *   [VideoDebug:comp]   — composition / active clips
 *   [VideoDebug:webgl]  — WebGL compositor
 *   [VideoDebug:raf]    — RAF loop timing
 *   [VideoDebug:render] — render orchestrator
 *   [VideoDebug:effect] — effect application
 *   [VideoDebug:audio]  — audio state
 */

export type DebugCategory =
  | "player"
  | "cache"
  | "ph"
  | "comp"
  | "webgl"
  | "raf"
  | "render"
  | "effect"
  | "audio"
  | "filter"
  | "segment"
  | "gpu"
  | "bake"
  | "store"
  | "media"
  | "invalidate"
  | "opfs"
  | "planner"
  | "queue"
  | "proxy"
  | "validator";

import { getDiagLevel, DiagLevel } from "../render/diagnostics";

const ENABLED = true;

/**
 * Per-frame VideoDebug console traffic is gated behind the FULL diag level
 * (`?diag=FULL`). At the default BASIC level the hot paths stay silent: a
 * structured log with a mapped object payload, ~30/sec across dozens of call
 * sites, is itself main-thread work competing with the frames (the RAF
 * starvation the native-preview lag investigation measured). The 1-sec
 * summaries and FRAME SKIP warnings are separate instruments and stay on.
 */
function videoDebugAllowed(): boolean {
  if (!ENABLED) return false;
  try {
    return getDiagLevel() >= DiagLevel.FULL;
  } catch {
    return false;
  }
}

// Frame counter for correlating events across categories
let _frameCount = 0;
let _lastFrameTime = 0;

// Aggregated frame-skip state — one summary line per second.
let _frameSkipCounterAtLastSummary = 0;
let _worstDeltaSinceLastSummary = 0;

/**
 * The last time the per-event FRAME SKIP warn was printed.
 *
 * SEPARATE from `_lastFrameSkipSummary`: the warn and the aggregate summary
 * have independent cadences, and sharing one timestamp made them mutually
 * exclusive — the warn consumed the window, so the summary never fired.
 */
let _lastFrameSkipConsole: number = 0;
/** The last time the aggregated FRAME SKIP SUMMARY was printed. */
let _lastFrameSkipSummary: number = 0;
const FRAME_SKIP_CONSOLE_INTERVAL = 1000; // ms

/**
 * RenderMs bridge: composition.tsx writes the PRIOR commit's React Profiler
 * actualDuration to window.__compositionRenderMs on every render; this reads it
 * for FRAME SKIP lines so a single capture filter carries both numbers.
 */
function __readRenderMs(): number {
  if (typeof window === "undefined") return 0;
  const n = (window as any).__compositionRenderMs;
  return typeof n === "number" ? Math.round(n * 100) / 100 : 0;
}

// Store-cascade bridge: engine-core.ts writes the current 1s window of
// SET_PLAYHEAD dispatch cost + active listener count to window.__storePerf.
function __readStorePerf(): string {
  if (typeof window === "undefined") return "store:-";
  const s = (window as any).__storePerf;
  if (!s || s.playheadCount === 0) return "store:-";
  return `store:${s.playheadAvg.toFixed(1)}avg/${s.playheadMax.toFixed(1)}max L:${s.listeners}`;
}

// Media-clock bridge: composition.tsx writes the current 1s window of max
// media lag + frozen samples to window.__mediaPerf.
function __readMediaPerf(): string {
  if (typeof window === "undefined") return "media:-";
  const m = (window as any).__mediaPerf;
  if (!m || m.samples === 0) return "media:-";
  return `media:lag${m.maxLag.toFixed(0)}ms fr:${m.frozen}/${m.samples}`;
}

export function getFrameCount(): number {
  return _frameCount;
}

/** Test-only: clear the frame-skip throttle and its accumulators. */
export function __resetFrameSkipThrottleForTests(): void {
  _lastFrameTime = 0;
  _lastFrameSkipConsole = 0;
  _lastFrameSkipSummary = 0;
  _frameSkipCounterAtLastSummary = 0;
  _worstDeltaSinceLastSummary = 0;
}

// Call this from the playhead RAF loop to increment the frame counter
export function tickFrame(): number {
  const now = performance.now();
  if (_lastFrameTime > 0) {
    const delta = now - _lastFrameTime;
    const perf = `renderMs:${__readRenderMs()}ms ${__readStorePerf()} ${__readMediaPerf()}`;
    // Track the worst gap seen in the current summary window.
    if (delta > _worstDeltaSinceLastSummary) {
      _worstDeltaSinceLastSummary = delta;
    }
    // ── Per-event throttling: at most one console.warn per second ───────────
    if (delta > 33 || delta > 50) {
      if (now - _lastFrameSkipConsole >= FRAME_SKIP_CONSOLE_INTERVAL) {
        _lastFrameSkipConsole = now;
        if (delta > 33) {
          // >2 frames worth at 30fps
          console.warn(
            `[VideoDebug:raf] FRAME SKIP #${_frameCount}: ${delta.toFixed(1)}ms gap (expected ~33ms at 30fps) @${now.toFixed(0)}ms ${perf}`,
          );
        } else if (delta > 50) {
          // Large skip — likely a major thread block
          console.warn(
            `[VideoDebug:raf] LARGE FRAME SKIP #${_frameCount}: ${delta.toFixed(1)}ms gap @${now.toFixed(0)}ms ${perf}`,
          );
        }
      }
    }
    // ── Aggregated 1/s summary ────────────────────────────────────────────
    // Track skipped-frame count and worst delta since last summary using
    // module-level accumulators. Emit one consolidated line per second so the
    // UI thread is not flooded with per-task output.
    if (now - _lastFrameSkipSummary >= FRAME_SKIP_CONSOLE_INTERVAL) {
      const framesSinceLast = _frameCount - _frameSkipCounterAtLastSummary;
      const worst = _worstDeltaSinceLastSummary;
      console.log(
        `[VideoDebug:raf] FRAME SKIP SUMMARY: framesSinceLast=${framesSinceLast} worstDeltaMs=${worst.toFixed(
          1,
        )}ms frameCount=${_frameCount} @${now.toFixed(0)}ms`,
      );
      // Reset accumulators for the next second
      _frameSkipCounterAtLastSummary = _frameCount;
      _worstDeltaSinceLastSummary = 0;
      _lastFrameSkipSummary = now;
    }
  }
  _lastFrameTime = now;
  _frameCount++;
  return _frameCount;
}

// Throttled logger — only logs once per N calls per category
const _callCounts: Record<string, number> = {};
const THROTTLE_INTERVAL = 300; // log every 300 calls per category

export function dbgThrottled(
  category: DebugCategory,
  message: string,
  data?: Record<string, unknown>,
): void {
  if (!videoDebugAllowed()) return;
  const key = `${category}:${message}`;
  const current = _callCounts[key] || 0;
  const next = current + 1;
  _callCounts[key] = next;
  if (next % THROTTLE_INTERVAL === 1) {
    console.log(
      `[VideoDebug:${category}] (x${next}) ${message}`,
      data ?? "",
    );
  }
}

// One-shot logger — only logs the first time a specific event fires
const _onceSeen = new Set<string>();

export function dbgOnce(
  category: DebugCategory,
  message: string,
  data?: Record<string, unknown>,
): void {
  if (!ENABLED) return;
  const key = `${category}:${message}`;
  if (_onceSeen.has(key)) return;
  _onceSeen.add(key);
  console.log(`[VideoDebug:${category}] (once) ${message}`, data ?? "");
}

// Main debug log function
export function dbg(
  category: DebugCategory,
  message: string,
  data?: Record<string, unknown>,
): void {
  if (!videoDebugAllowed()) return;
  const ts = performance.now().toFixed(1);
  const frame = _frameCount;
  // Critical path events always use console.warn so they appear even
  // when console.log is filtered in DevTools.
  const isCritical =
    message.includes("PATH SWITCH") ||
    message.includes("NO ACTIVE CLIPS") ||
    message.includes("FRAME SKIP") ||
    message.includes("BOUNDARY") ||
    message.includes("FAILED") ||
    message.includes("ERROR") ||
    message.includes("BLACK SCREEN");
  if (isCritical) {
    console.warn(
      `[VideoDebug:${category}] [F${frame} @${ts}ms] ${message}`,
      data ?? "",
    );
  } else {
    console.log(
      `[VideoDebug:${category}] [F${frame} @${ts}ms] ${message}`,
      data ?? "",
    );
  }
}

// Debug group — opens a collapsible group in DevTools
export function dbgGroup(
  category: DebugCategory,
  label: string,
): void {
  if (!videoDebugAllowed()) return;
  console.group(`[VideoDebug:${category}] ${label}`);
}

export function dbgGroupEnd(): void {
  if (!ENABLED) return;
  console.groupEnd();
}

// Performance measurement wrapper
export function dbgPerf<T>(
  category: DebugCategory,
  label: string,
  fn: () => T,
): T {
  if (!ENABLED) return fn();
  const start = performance.now();
  const result = fn();
  const elapsed = performance.now() - start;
  if (elapsed > 1) {
    // only log if >1ms
    console.log(
      `[VideoDebug:${category}] PERF ${label}: ${elapsed.toFixed(2)}ms`,
    );
  }
  return result;
}

// Async performance measurement wrapper
export async function dbgPerfAsync<T>(
  category: DebugCategory,
  label: string,
  fn: () => Promise<T>,
): Promise<T> {
  if (!ENABLED) return fn();
  const start = performance.now();
  const result = await fn();
  const elapsed = performance.now() - start;
  if (elapsed > 1) {
    console.log(
      `[VideoDebug:${category}] PERF ${label}: ${elapsed.toFixed(2)}ms`,
    );
  }
  return result;
}

// State change logger — only logs when value actually changes
export function dbgState<T>(
  category: DebugCategory,
  label: string,
  prev: T,
  next: T,
): T {
  if (!ENABLED) return next;
  if (prev !== next) {
    console.log(
      `[VideoDebug:${category}] STATE ${label}: ${JSON.stringify(prev)} → ${JSON.stringify(next)}`,
    );
  }
  return next;
}

// Dump current pipeline state summary
export function dumpPipelineState(): void {
  if (!ENABLED) return;
  console.group("[VideoDebug] Pipeline State Summary");
  console.log("Frame count:", _frameCount);
  console.log("Last frame time:", _lastFrameTime.toFixed(1) + "ms");
  console.groupEnd();
}

// Expose to window for browser console access
if (typeof window !== "undefined") {
  (window as any).__videoDebug = {
    dump: dumpPipelineState,
    frameCount: () => _frameCount,
    clear: () => {
      Object.keys(_callCounts).forEach((k) => delete _callCounts[k]);
      _onceSeen.clear();
      console.log("[VideoDebug] Cleared all throttled/once logs");
    },
  };
  // Startup confirmation — if you see this in the browser console, logging is active
  console.warn("[VideoDebug] ✅ Debug logging ACTIVE — filter console by [VideoDebug]");
  console.warn("[VideoDebug] Frame skip detection: gap >33ms = skip, >50ms = large skip");
}