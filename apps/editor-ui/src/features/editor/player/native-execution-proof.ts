/**
 * player/native-execution-proof.ts — Fix 7
 *
 * THE QUESTION THIS ANSWERS
 * -------------------------
 * Several playback surfaces are written so that they route through the native
 * engine *if the shell is present*, and otherwise fall through to the web
 * implementation:
 *
 *   - `player.tsx`            — the live tree vs the cached `<video>` vs the
 *                               native raster overlay
 *   - `use-timeline-events.ts` — transport intent -> `driveNativeTransport`,
 *                               with the Remotion ref handling the web case
 *   - `live-playhead.ts`      — native clock vs the media/Remotion clock
 *   - `preview-transport.tsx` — native transport vs the local transport
 *
 * That is the correct design (I.6: the web build is the frozen reference), but
 * it makes a specific failure invisible: **when the native path is silently not
 * taken, the editor still works — it just quietly runs the TypeScript path.**
 * Everything looks fine. Nothing errors. So "is the native path actually being
 * used?" cannot be answered by watching the UI.
 *
 * WHAT THIS MODULE IS
 * -------------------
 * A per-surface record of which implementation actually ran, for the most recent
 * frame/tick. Each gated site reports its decision exactly once per invocation;
 * the record is read back by the manual test (and by the debug panel) to prove
 * native-vs-TS execution rather than assume it.
 *
 * WHAT THIS MODULE IS NOT
 * -----------------------
 * - **Not a fallback.** It never changes which path runs. The `record*`
 *   functions are pure observations appended after the decision was made; a
 *   test asserts no gated site branches on this module's output.
 * - **Not enabled by default.** Outside the shell `isExecutionProofEnabled()`
 *   is permanently false, so the browser build writes nothing and reads nothing
 *   — the frozen web DOM and the frozen web behaviour are untouched.
 * - **Not a parallel native path.** It observes the existing sites; the user's
 *   constraint was explicit that the fix for this class of defect must not be a
 *   natively-only reimplementation.
 *
 * ENABLING IT
 * -----------
 * Shell only, and off by default. Either:
 *   - `?nativeExec=1` in the window URL, or
 *   - `window.__octaviusNativeExec = true` at the console, or
 *   - `setExecutionProofEnabled(true)` from the debug panel.
 * Disabling (or never enabling) leaves `snapshot()` reporting `enabled: false`
 * with no recorded surfaces, which is itself the "nothing was proven" answer —
 * the manual test must not read an empty record as a passing result, so
 * `snapshot()` distinguishes "off" from "on but nothing ran".
 */

import { isNativeShell } from "../bridge/native-event-bridge";

/**
 * The playback surfaces that gate native-vs-TypeScript behaviour. Kept as a
 * closed union so a snapshot can report "not reached" for a surface rather than
 * omitting it — an absent surface and a surface that ran the TS path are
 * different findings and must not look the same.
 */
export type ExecutionSurface =
	| "player.preview-raster"
	| "timeline.transport"
	| "live.playhead"
	| "preview.transport"
	| "timeline.audio";

export const EXECUTION_SURFACES: readonly ExecutionSurface[] = [
	"player.preview-raster",
	"timeline.transport",
	"live.playhead",
	"preview.transport",
	"timeline.audio",
];

/**
 * Which implementation a surface actually used.
 *
 * `degraded` (plan V2 Lock 7) is a native-mode-only outcome: the native
 * capability exists but was deliberately stood down for this invocation (e.g.
 * a clip carrying both a web source and a native path, which would otherwise
 * play through both engines). It is reported distinctly from `typescript` so a
 * deliberate stand-down can never be confused with "the native path was never
 * taken" — the two demand different follow-ups.
 */
export type ExecutionPath = "native" | "typescript" | "degraded";

export interface SurfaceRecord {
	/** The implementation that ran. */
	path: ExecutionPath;
	/** Why — a short, stable reason string for the manual test's table. */
	reason: string;
	/** Monotonic invocation count for this surface, so "did it keep running" is answerable. */
	count: number;
	/** `performance.now()` of the most recent invocation. */
	at: number;
}

export interface ExecutionProofSnapshot {
	/** False means nothing was recorded because the proof is off — NOT a pass. */
	enabled: boolean;
	/** True when running inside the Tauri shell (the only place native is possible). */
	inShell: boolean;
	/** One record per surface that has run since enabling; missing ≠ native. */
	surfaces: Partial<Record<ExecutionSurface, SurfaceRecord>>;
	/** Surfaces that have never reported since enabling. */
	unreached: ExecutionSurface[];
}

// ─── classification ─────────────────────────────────────────────────────────

/**
 * The part of a native preview frame that decides what the raster surface
 * should report. Structural, so this stays dependency-free.
 */
export interface PreviewRasterEvidence {
	/** `details.src` of every clip the shell had to skip. */
	skipped_sources?: string[];
}

/**
 * Classify what the program monitor's pixels actually represent.
 *
 * WHY THIS IS NOT JUST `frame ? "native" : "typescript"`:
 * `ner_renderer` SKIPS a media clip whose source it cannot resolve — by design,
 * so a missing decoder never turns into invented pixels. `blob:` (what the old
 * web import path produces) is the live case. So a native frame CAN be produced
 * and still contain none of the user's media: the monitor is black while "a
 * native frame was painted" is *literally true*.
 *
 * Reporting `native` there is a false green inside the very tool built to catch
 * false greens — the user sees black and the readout tells them it worked. A
 * frame that had to skip media therefore reports `degraded`, naming what is
 * missing, so a black monitor is attributable rather than mysterious.
 *
 * Extracted as a pure function so the rule is testable: the only caller is a
 * React effect on a component this repo's test environment cannot mount.
 */
export function classifyPreviewRaster(frame: PreviewRasterEvidence | null): {
	path: ExecutionPath;
	reason: string;
} {
	if (frame == null) {
		return { path: "typescript", reason: "no-native-frame" };
	}
	const missing = frame.skipped_sources ?? [];
	if (missing.length === 0) {
		return { path: "native", reason: "native-frame-painted" };
	}
	const extra = missing.length > 1 ? ` (+${missing.length - 1} more)` : "";
	return {
		path: "degraded",
		reason: `media-source-unresolvable: ${missing[0]}${extra}`,
	};
}

// ─── enablement ─────────────────────────────────────────────────────────────

/**
 * Off unless explicitly enabled, and never enable-able outside the shell: the
 * web build has no native path to prove, so recording there would only risk
 * perturbing the frozen reference.
 */
let enabled = false;

/** Read the URL flag / console flag, but only in the shell. */
function readEnablementFromEnvironment(): boolean {
	if (!isNativeShell()) return false;
	try {
		if ((window as unknown as { __octaviusNativeExec?: boolean }).__octaviusNativeExec === true) {
			return true;
		}
		const params = new URLSearchParams(window.location.search);
		const v = params.get("nativeExec");
		return v === "1" || v === "true";
	} catch {
		return false;
	}
}

export function isExecutionProofEnabled(): boolean {
	if (!enabled) {
		// Late read: the flags may be set after module init (console, or a
		// navigation that adds the query param without reloading the bundle).
		if (readEnablementFromEnvironment()) enabled = true;
	}
	return enabled;
}

/** Enable/disable from the debug panel or a test. Outside the shell this cannot enable. */
export function setExecutionProofEnabled(next: boolean): void {
	enabled = next && isNativeShell();
	if (!enabled) {
		records.clear();
	}
}

// ─── recording ──────────────────────────────────────────────────────────────

const records = new Map<ExecutionSurface, SurfaceRecord>();

/**
 * Record that `surface` ran via `path`. Called immediately after a gated site
 * has decided, and never read back by that site — the decision must stand on
 * its own conditions, with this module purely reporting it.
 */
export function recordExecution(
	surface: ExecutionSurface,
	path: ExecutionPath,
	reason: string,
): void {
	if (!isExecutionProofEnabled()) return;
	const prev = records.get(surface);
	records.set(surface, {
		path,
		reason,
		count: (prev?.count ?? 0) + 1,
		at: typeof performance !== "undefined" ? performance.now() : Date.now(),
	});
}

/**
 * Correct the most recent verdict for `surface` — WITHOUT incrementing the
 * invocation count.
 *
 * WHY THIS EXISTS
 * ---------------
 * Several gated sites route to native fire-and-forget, so the DECISION ("send
 * this to Rust") and the OUTCOME ("Rust did it") are separated by an async IPC
 * round-trip and can disagree. Recording only the decision makes the readout
 * optimistic: it reports `native` for a dispatch that then **failed**, which is
 * exactly how a `SET_PLAYER_REF`-style rejection stayed invisible while the
 * table said the native path was running.
 *
 * The attempt is still recorded immediately, so a dispatch that never settles
 * reads as an attempt rather than as "the surface was never exercised". This
 * corrects the verdict once the outcome is known, which is what makes the
 * record mean *"which implementation actually ran"* rather than *"which
 * implementation we asked for"*.
 *
 * A no-op when the proof is off, and when `surface` has no record yet — a
 * verdict that was never made cannot be revised, and inventing one would
 * collapse the `unreached` ≠ "it ran" distinction the snapshot depends on.
 */
export function reviseExecution(
	surface: ExecutionSurface,
	path: ExecutionPath,
	reason: string,
): void {
	if (!isExecutionProofEnabled()) return;
	const prev = records.get(surface);
	if (!prev) return;
	records.set(surface, {
		path,
		reason,
		count: prev.count,
		at: typeof performance !== "undefined" ? performance.now() : Date.now(),
	});
}

export function getExecutionProofSnapshot(): ExecutionProofSnapshot {
	const inShell = isNativeShell();
	const surfaces: Partial<Record<ExecutionSurface, SurfaceRecord>> = {};
	const unreached: ExecutionSurface[] = [];
	for (const s of EXECUTION_SURFACES) {
		const r = records.get(s);
		if (r) surfaces[s] = { ...r };
		else unreached.push(s);
	}
	return { enabled: isExecutionProofEnabled(), inShell, surfaces, unreached };
}

/** Clear the record without changing enablement (used between manual test steps). */
export function resetExecutionProof(): void {
	records.clear();
}

/**
 * The verdict for one surface, for a table cell.
 *
 * `unreached` is deliberately NOT reported as `typescript`: a surface that never
 * ran proves nothing about the fallback, and collapsing the two would let "the
 * native path is silently inactive" masquerade as "the TS path is correct".
 * `degraded` (Lock 7) is surfaced verbatim so a deliberate native stand-down
 * reads as its own outcome rather than a pass or a silent TS takeover.
 */
export function describeSurface(
	snapshot: ExecutionProofSnapshot,
	surface: ExecutionSurface,
): string {
	if (!snapshot.enabled) return "proof off";
	const r = snapshot.surfaces[surface];
	if (!r) return "unreached";
	return `${r.path} (${r.reason}, n=${r.count})`;
}

/**
 * Which tone a summary of one snapshot should use.
 *
 * Pure helper (formerly rendered by the deleted monitor-strip readout):
 * `degraded` always reads as `mixed` so a deliberate stand-down is visible,
 * never green.
 */
export function proofTone(snapshot: ExecutionProofSnapshot): "off" | "native" | "mixed" | "ts" {
	if (!snapshot.enabled) return "off";
	const paths = Object.values(snapshot.surfaces).map((r) => r.path);
	if (paths.length === 0) return "off";
	if (paths.some((p) => p === "degraded")) return "mixed";
	if (paths.every((p) => p === "native")) return "native";
	if (paths.every((p) => p === "typescript")) return "ts";
	return "mixed";
}

/**
 * One line per surface, suitable for a compact report. Never collapses
 * `unreached` into `typescript`.
 */
export function proofLines(snapshot: ExecutionProofSnapshot): string[] {
	return EXECUTION_SURFACES.map((s) => `${s}: ${describeSurface(snapshot, s)}`);
}
