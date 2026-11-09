// Split module entry point (mechanical restructure — public API unchanged).
/**
 * transition-debug.ts
 * ─────────────────────────────────────────────────────────────
 * Execution trace infrastructure for transition debugging.
 *
 * Logs execution flow, not telemetry. Every stage gets
 * START → END → RESULT. Only flags frames exceeding budget
 * or stages that fail/timeout.
 *
 * Debug activation:
 *   window.__TRANSITION_DEBUG__ = true;
 *   // or
 *   TRANSITION_DEBUG=true npm run dev
 *
 * Usage:
 *   import { transitionDebug } from "./transition-debug";
 *
 *   transitionDebug.startTransition("t1", { transitionId: "t1", kind: "cross-fade" });
 *   transitionDebug.recordEvent("t1", "activation", currentTimeMs, { kind: "cross-fade" });
 *   // ... do work ...
 *   transitionDebug.endTransition("t1");
 */

// ─────────────────────────────────────────────────────────────
// DEBUG GATE
// ─────────────────────────────────────────────────────────────
export {
	isTransitionDebugEnabled,
	TransitionTrace,
} from "./part_01";
export type {
	StageRecord,
	TraceEvent,
	TransitionTraceConfig,
	RenderSessionConfig,
	ResourceSnapshotData,
	FrameBudgetConfig,
} from "./part_01";
export {
	TransitionWatchdog,
	FrameBudgetDetector,
	captureResourceSnapshot,
	logResourceSnapshot,
	RenderSession,
	SchedulerLogger,
	getDefaultWatchdog,
	transitionDebug,
} from "./part_02";
export type {
	StageStats,
	FrameAvailabilityState,
	FrameTiming,
	TransitionSummary,
} from "./part_02";
export {
	TransitionPerformanceStats,
	transitionPerfStats,
	logVideoState,
} from "./part_03";
export type { VideoStateResult } from "./part_03";
