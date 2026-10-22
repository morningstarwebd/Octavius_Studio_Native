/**
 * render/perf-probe.ts — Phase 0 attribution seam (dev-gated, strippable).
 *
 * WHY THIS EXISTS
 * ---------------
 * Playback stutter has two candidate owners — the WebView main thread (React /
 * store cascade) and the native renderer (CPU raster) — and the current
 * telemetry cannot tell them apart:
 *
 *   - `EngineStore` measures the *total* dispatch cost, never per listener, so a
 *     150 ms block cannot be attributed to the subscriber that caused it;
 *   - `PerformanceObserver('longtask')` reports a duration but cannot name the
 *     JS that produced it;
 *   - the shared-preview counters are cumulative booleans (`presented` is
 *     incremented in the same statement as `uploaded`), so they cannot express
 *     a frame *rate*.
 *
 * This module is the single place all three instruments publish into, so the
 * whole layer can be disabled — or deleted — by touching one file. It is
 * OFF by default: `perfProbeEnabled()` is a single property read, and every
 * caller is expected to guard its own instrumentation with it.
 *
 * HOW TO USE
 * ----------
 *   window.__octaviusPerf = true            // or setPerfProbeEnabled(true)
 *   // ... play for ~20s ...
 *   takePerfProbeSnapshot()                 // structured copy
 *
 * Sections are written by the instrument that owns them (`store-listeners`,
 * `long-tasks`, `shared-preview`, …) and are REPLACED wholesale on each publish,
 * so a section is never a merge of stale and fresh numbers.
 *
 * This is diagnostic instrumentation, not a profiler: it must stay cheap enough
 * to leave in the tree while a bottleneck is being hunted, and it must be
 * removable in one commit once it has done its job.
 */

import { perfModeEnabled } from "../utils/perf-mode";

type PerfSection = Record<string, unknown>;

interface ProbeState {
	enabled: boolean;
	sections: Map<string, PerfSection>;
}

const globalRef = globalThis as typeof globalThis & {
	__octaviusPerf?: unknown;
	__octaviusPerfSections?: Map<string, PerfSection>;
};

/** Live section map. Kept off `window` so the snapshot can be a plain copy. */
function sections(): Map<string, PerfSection> {
	let map = globalRef.__octaviusPerfSections;
	if (!map) {
		map = new Map<string, PerfSection>();
		globalRef.__octaviusPerfSections = map;
	}
	return map;
}

/**
 * Whether the probe is armed.
 *
 * Reading the window flag directly (rather than a module-local boolean) is
 * deliberate: it lets a probe be turned on from DevTools *after* boot, with no
 * reload and no dispatch through the app.
 *
 * The performance mode overrides it OFF. The probe brackets the
 * shared-buffer upload - a per-frame path - and the mode exists so a
 * developer can measure playback without the instrumentation's own cost.
 * `perfModeEnabled()` is a single property read, so this stays cheap.
 */
export function perfProbeEnabled(): boolean {
	if (perfModeEnabled()) return false;
	return globalRef.__octaviusPerf === true;
}

/** Arm or disarm the probe. Does not clear already-published sections. */
export function setPerfProbeEnabled(enabled: boolean): void {
	globalRef.__octaviusPerf = enabled;
	if (!enabled) sections().clear();
}

/** Replace one section's payload. No-op while the probe is disarmed. */
export function publishPerfSection(name: string, payload: PerfSection): void {
	if (!perfProbeEnabled()) return;
	sections().set(name, payload);
}

/**
 * Merge keys into one section, creating it on first use.
 *
 * Used by instruments that append a few scalars per window (the 1-second
 * long-task sampler) rather than replacing a whole table.
 */
export function mergePerfSection(name: string, payload: PerfSection): void {
	if (!perfProbeEnabled()) return;
	const map = sections();
	const current = map.get(name);
	if (!current) {
		map.set(name, { ...payload });
		return;
	}
	for (const [key, value] of Object.entries(payload)) current[key] = value;
}

/** Drop one section (callers that own a window do this when their window ends). */
export function clearPerfSection(name: string): void {
	sections().delete(name);
}

/** Structured copy of everything published so far, plus the armed flag. */
export function takePerfProbeSnapshot(): {
	enabled: boolean;
	sections: Record<string, PerfSection>;
} {
	const out: Record<string, PerfSection> = {};
	for (const [name, payload] of sections()) {
		out[name] = { ...payload };
	}
	return { enabled: perfProbeEnabled(), sections: out };
}

// ─── Long-task attribution ──────────────────────────────────────────────────
//
// The Long Tasks API cannot name JS frames, so the probe brackets the work it
// knows about with `performance.mark`s and attributes a long task to the marks
// whose window contains the task. Marks are cheap (a monotonic clock write plus
// an entry in the performance timeline) and are only emitted while armed.

/** Marks retained for attribution. Old entries are pruned, never unbounded. */
const MARK_WINDOW_MS = 10_000;
const MAX_MARKS = 512;

interface TimedMark {
	name: string;
	startTime: number;
	duration: number;
}

let markRing: TimedMark[] = [];

/**
 * Bracket a named span with performance marks and remember it for attribution.
 *
 * Returns immediately when the probe is disarmed, so the caller's only cost
 * then is the `if`.
 */
export function markSpan(name: string, fn: () => void): void {
	if (!perfProbeEnabled()) {
		fn();
		return;
	}
	const start = performance.now();
	try {
		performance.mark(`${name}:start`);
		fn();
	} finally {
		const end = performance.now();
		try {
			performance.mark(`${name}:end`);
			performance.measure(name, `${name}:start`, `${name}:end`);
		} catch {
			// A missing mark pair must never break the measured work.
		}
		rememberMark({ name, startTime: start, duration: end - start });
	}
}

/** Async twin of {@link markSpan}; the span covers the awaited promise. */
export function markSpanAsync<T>(name: string, fn: () => Promise<T>): Promise<T> {
	if (!perfProbeEnabled()) return fn();
	return (async () => {
		const start = performance.now();
		try {
			performance.mark(`${name}:start`);
			return await fn();
		} finally {
			const end = performance.now();
			try {
				performance.mark(`${name}:end`);
				performance.measure(name, `${name}:start`, `${name}:end`);
			} catch {
				/* see markSpan */
			}
			rememberMark({ name, startTime: start, duration: end - start });
		}
	})();
}

function rememberMark(mark: TimedMark): void {
	markRing.push(mark);
	const cutoff = performance.now() - MARK_WINDOW_MS;
	// Ring stays small: drop everything older than the window, then hard-cap.
	while (markRing.length > 0 && markRing[0].startTime < cutoff) markRing.shift();
	if (markRing.length > MAX_MARKS) markRing.splice(0, markRing.length - MAX_MARKS);
}

/**
 * Marks whose span overlaps `[from, to]`, heaviest first.
 *
 * The window is padded backwards because a long task's `startTime` is when the
 * browser began the task, which can be slightly before the mark that opened
 * the work.
 */
export function marksOverlapping(from: number, to: number, limit = 6): TimedMark[] {
	const hits: TimedMark[] = [];
	for (const mark of markRing) {
		if (mark.startTime + mark.duration < from) continue;
		if (mark.startTime > to) break;
		hits.push(mark);
	}
	hits.sort((a, b) => b.duration - a.duration);
	return hits.slice(0, limit).map((m) => ({
		name: m.name,
		startTime: Math.round(m.startTime * 100) / 100,
		duration: Math.round(m.duration * 100) / 100,
	}));
}

/** Test-only: forget every remembered mark. */
export function __resetPerfProbeMarksForTests(): void {
	markRing = [];
}
