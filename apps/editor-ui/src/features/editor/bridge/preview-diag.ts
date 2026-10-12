/**
 * bridge/preview-diag.ts
 *
 * ONE diagnostic gate + line format for the entire paused-preview chain.
 *
 * WHY THIS EXISTS
 * ---------------
 * Preview failures (stale frame, black frame, slow slider, rejected edit)
 * all look identical on screen but have different causes at different steps:
 * UI value → native dispatch → render request → stage timings → publish.
 * Every step logs one `[PV]` line with the same request/revision vocabulary
 * so a manual session can be read top-to-bottom like a trace.
 *
 * VISIBILITY
 * ----------
 * Lines print in the webview devtools console when running inside the native
 * shell. Default is ON (a diagnostic session must not miss events); mute by
 * setting `globalThis.__OCTAVIUS_NATIVE_DIAG__ = false` in devtools, via
 * `localStorage["octavius:native-diag"] = "0"`, or via `setPreviewDiagMuted`.
 * Errors (`pvError`) always print — a failed frame must never be silent.
 *
 * CORRELATION WITH RUST
 * ---------------------
 * The shell logs the same request IDs on target `native_preview`
 * (`RUST_LOG` shows them by default). Match `req=<n>` across both sides to
 * follow one frame from slider tick to published pixels.
 *
 * Leaf module: no imports, safe for tests and for bridge/ + player/ alike
 * (player/ already imports from bridge/, so the reverse direction would be
 * a cycle).
 */

/** Mute switch for automated runs that assert on console silence. */
let muted = false;

/** Test/automation kill-switch. Production code never calls this. */
export function setPreviewDiagMuted(mute: boolean): void {
	muted = mute;
}

/** Test seam: forget the mute switch between assertions. */
export function __resetPreviewDiagForTests(): void {
	muted = false;
}

/**
 * True when `[PV]` lines may print. Order: explicit mute (flag, storage,
 * `setPreviewDiagMuted`) wins; otherwise ON — missing an event costs more
 * than one extra console line during a diagnostic session.
 */
export function previewDiagEnabled(): boolean {
	if (muted) return false;
	try {
		const g = globalThis as Record<string, unknown>;
		if (g.__OCTAVIUS_NATIVE_DIAG__ === false) return false;
		if (g.__OCTAVIUS_NATIVE_DIAG__ === true) return true;
		const storage = (g as { localStorage?: { getItem(k: string): string | null } }).localStorage;
		const stored = storage?.getItem("octavius:native-diag");
		if (stored === "0" || stored === "off") return false;
		if (stored === "1" || stored === "on") return true;
	} catch {
		// Storage access can throw (sandboxed iframe); fall through to default.
	}
	return true;
}

/** One diagnostic line. Shell-gating stays with the caller. */
export function pvLog(message: string, ...rest: unknown[]): void {
	if (!previewDiagEnabled()) return;
	console.log(`[PV] ${message}`, ...rest);
}

/** Diagnostic warning. Honors the same mute switch as `pvLog`. */
export function pvWarn(message: string, ...rest: unknown[]): void {
	if (!previewDiagEnabled()) return;
	console.warn(`[PV] ${message}`, ...rest);
}

/** Errors always print — a failed frame must never be silent. */
export function pvError(message: string, ...rest: unknown[]): void {
	console.error(`[PV] ${message}`, ...rest);
}
