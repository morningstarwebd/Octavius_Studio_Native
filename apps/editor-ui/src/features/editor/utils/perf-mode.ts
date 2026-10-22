/**
 * utils/perf-mode.ts
 *
 * A DEVELOPMENT performance mode: silence the high-volume diagnostics that
 * the dev build turns into UI-thread work, WITHOUT losing the evidence.
 *
 * WHY THIS EXISTS
 * ---------------
 * In the dev build every `console.log` is intercepted by the Next.js dev
 * overlay and forwarded to the dev server - ON THE SAME WebView2 UI THREAD
 * that has to acknowledge the native shared-buffer presentation post. A
 * saturated UI thread makes that acknowledgement miss its 100 ms deadline,
 * and the failure chain that follows degrades presentation for good:
 *
 *     UI thread busy -> shared post times out -> (before the N43 fix) the
 *     PNG fallback is armed and pays a PNG encode on the SAME busy thread
 *     -> more congestion -> the latch holds for 30 frames
 *
 * So the dev build can poison the very measurement it is trying to take.
 * This switch lets a developer turn the flood off while benchmarking
 * playback, and turn it back on when they need the trace.
 *
 * WHAT IT DOES
 * ------------
 *   - console output is SUPPRESSED. The messages are still recorded in a
 *     bounded ring buffer and can be dumped on demand, so nothing is lost.
 *   - the perf probe is DISARMED (it is off by default anyway; the mode
 *     makes that explicit rather than incidental).
 *   - ERRORS still print. A failed frame must never be silent.
 *
 * HOW TO TURN IT ON
 * -----------------
 * Runtime, no reload, no rebuild:
 *
 *     globalThis.__OCTAVIUS_PERF_MODE__ = true     // off again with false
 *
 * Persisted per origin (takes effect on the next load):
 *
 *     localStorage["octavius:perf-mode"] = "1"     // "0" to turn it back off
 *
 * Or per session, via the URL:
 *
 *     ?perf=quiet
 *
 * WHY THE FLAG IS CACHED
 * ----------------------
 * `perfModeEnabled()` is called from the per-frame path (the perf probe
 * brackets the shared-buffer upload), so it must be a single property read.
 * The persisted values are read ONCE at module load to seed the flag; after
 * that only the explicit `globalThis` assignment changes it, which is what
 * makes the runtime switch instant.
 */

const globalRef = globalThis as typeof globalThis & {
	__OCTAVIUS_PERF_MODE__?: unknown;
};

const STORAGE_KEY = "octavius:perf-mode";

/**
 * The persisted preference, read once at module load.
 *
 * Order: the URL parameter wins (it is the most explicit statement of
 * intent), then the stored preference, then off.
 */
function readPersistedPreference(): boolean {
	try {
		if (typeof window !== "undefined") {
			const params = new URLSearchParams(window.location.search);
			const param = params.get("perf");
			if (param === "quiet" || param === "1") return true;
			if (param === "normal" || param === "0") return false;
		}
	} catch {
		// `window.location` can throw in exotic embeddings. Fall through.
	}
	try {
		const stored = globalThis.localStorage?.getItem(STORAGE_KEY);
		if (stored === "1" || stored === "on") return true;
		if (stored === "0" || stored === "off") return false;
	} catch {
		// Storage can throw (sandboxed iframe). Default to off.
	}
	return false;
}

// Seed the flag once. An explicit assignment made before this module loaded
// wins, so a script can set it early and have it stick.
if (globalRef.__OCTAVIUS_PERF_MODE__ === undefined) {
	globalRef.__OCTAVIUS_PERF_MODE__ = readPersistedPreference();
}

/**
 * True when the high-volume diagnostic output must be suppressed.
 *
 * One property read: this is called from the per-frame path.
 */
export function perfModeEnabled(): boolean {
	return globalRef.__OCTAVIUS_PERF_MODE__ === true;
}

/** Turn the mode on or off at runtime. */
export function setPerfMode(enabled: boolean): void {
	globalRef.__OCTAVIUS_PERF_MODE__ = enabled;
}

/** Bounded ring of messages suppressed while the mode was on. */
const SUPPRESSED_RING_CAPACITY = 500;
const suppressed: string[] = [];

/**
 * Record a message the mode kept off the console.
 *
 * The ring is bounded so a long session cannot grow it without limit.
 */
export function recordSuppressed(message: string): void {
	if (suppressed.length >= SUPPRESSED_RING_CAPACITY) {
		suppressed.shift();
	}
	suppressed.push(message);
}

/**
 * The messages the mode kept off the console, oldest first.
 *
 * This is the "evidence is not lost" half of the contract: a developer can
 * switch the mode on, reproduce, and then read back exactly what was
 * suppressed.
 */
export function readSuppressed(): string[] {
	return [...suppressed];
}

/** Forget the suppressed messages. */
export function clearSuppressed(): void {
	suppressed.length = 0;
}

/** Test-only: reset the mode and the ring. */
export function __resetPerfModeForTests(): void {
	globalRef.__OCTAVIUS_PERF_MODE__ = false;
	suppressed.length = 0;
}
