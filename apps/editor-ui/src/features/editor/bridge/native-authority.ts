/**
 * bridge/native-authority.ts
 *
 * Lock 2 — the ONE place that answers "who owns project state right now?".
 *
 * THE PROBLEM THIS FILE EXISTS TO REMOVE
 * --------------------------------------
 * Until now the TS engine was a co-writer in native mode: the facade ran the
 * TS reducer FIRST and then mirrored the same command to Rust. Both stores
 * applied every edit. They agreed in practice only because the command object
 * was shared, but the *authority* was split — two writers, one revision each,
 * reconciled by convention. Lock 2 forbids that: "within native mode there is
 * exactly one project-state writer: Rust."
 *
 * WHAT CHANGES AT THE FINAL STATE
 * -------------------------------
 * In `native-authority` mode the facade's local leg stops being an authority.
 * It still runs — the UI must stay responsive at 60fps and cannot await IPC on
 * every keystroke — but it runs as an OPTIMISTIC PREVIEW: the local reducer
 * result is applied to the TS store for immediate paint, marked non-undoable
 * (the native history owns undo), and is superseded by the Rust truth at the
 * next hydrate boundary. Rust remains the only writer of record; the TS store
 * is a mirror that may hold a transient, uncommitted projection.
 *
 * WHY NOT DELETE THE LOCAL LEG
 * ----------------------------
 * Deleting it makes every edit wait for IPC round-trip before the UI moves —
 * a latency regression on a frozen UI. The optimistic-preview shape keeps the
 * perceived behaviour identical (Lock: "the user should not notice") while
 * moving authorship to Rust.
 *
 * MODE SELECTION (and why it is not a silent default)
 * ---------------------------------------------------
 * Modes are explicit and read once, in the shell only:
 *   - `mirror`            — migration mode: local TS dispatch is a real
 *                           co-writer. Web build always behaves this way too.
 *   - `native-authority`  — Lock 2 final state: Rust is the sole writer.
 *
 * The default flips to `native-authority` inside the shell once the proof gate
 * (Lock 6 exit: frame parity + in/out + loop + scrub + seek via
 * `verify/capture-preview.mjs`) is green. Until then it stays `mirror`, so no
 * existing verified behaviour changes without that explicit signal — the same
 * discipline Lock 6 uses for the preview default. Outside the shell the answer
 * is ALWAYS `mirror`, because the web build has no Rust writer at all.
 *
 * OVERRIDE (diagnostic / recovery, Lock 6 + Lock 7)
 * -------------------------------------------------
 * The mode can be forced for diagnostics without a rebuild:
 *   - `?nativeAuthority=1` / `?nativeAuthority=0` in the window URL, or
 *   - `window.__octaviusNativeAuthority = true|false` at the console.
 * A forced override is recorded so the execution proof can report that the
 * shell is not running stock behaviour (never a silent deviation).
 */

import { isNativeShell } from "./native-event-bridge";

/** Who writes project state in the current process. */
export type AuthorityMode = "mirror" | "native-authority";

/**
 * The build-time default for the shell. Flip to `"native-authority"` to make
 * Rust the sole writer by default (Lock 2 exit condition). Kept as a single
 * constant so the flip is one line, reviewed once, and greppable.
 */
export const NATIVE_AUTHORITY_DEFAULT: AuthorityMode = "native-authority";

/** URL query flag that overrides the default for diagnostics/recovery. */
export const NATIVE_AUTHORITY_QUERY_FLAG = "nativeAuthority";

let forced: AuthorityMode | null = null;
/**
 * True when `forced` came from the environment rather than the build default.
 * Captured at read time and never re-derived — an override must be reportable
 * without re-consulting `window` (which would clobber the memo).
 */
let overrideInEffect = false;
/** True once the environment has been consulted (so we read `window` once). */
let envRead = false;
/** Set by the test hook: skip the environment entirely and use `forced`. */
let testPinned = false;

/**
 * Read a diagnostic override from the environment, shell-only. Never applies
 * in the browser build: the web product has one authority (TS) and no override
 * may imply otherwise.
 */
function readForcedOverride(): AuthorityMode | null {
	if (!isNativeShell()) return null;
	try {
		const w = window as unknown as { __octaviusNativeAuthority?: boolean };
		if (typeof w.__octaviusNativeAuthority === "boolean") {
			return w.__octaviusNativeAuthority ? "native-authority" : "mirror";
		}
		const params = new URLSearchParams(window.location.search);
		const v = params.get(NATIVE_AUTHORITY_QUERY_FLAG);
		if (v === "1" || v === "true") return "native-authority";
		if (v === "0" || v === "false") return "mirror";
	} catch {
		/* window unavailable — fall through to the default */
	}
	return null;
}

/**
 * The authority mode for this process.
 *
 * Resolves to `mirror` outside the shell, unconditionally: the web build is
 * the frozen reference and Rust is not present to own anything.
 *
 * The environment is consulted at most once (the flags do not change mid-run),
 * and a test pin short-circuits it entirely.
 */
export function getAuthorityMode(): AuthorityMode {
	if (!isNativeShell()) return "mirror";
	if (!envRead) {
		forced = readForcedOverride();
		overrideInEffect = forced !== null;
		envRead = true;
	}
	return forced ?? NATIVE_AUTHORITY_DEFAULT;
}

/** True when Rust is the single writer of record (Lock 2 final state). */
export function isNativeAuthority(): boolean {
	return getAuthorityMode() === "native-authority";
}

/**
 * True when a diagnostic override is in effect (reported, never silent).
 *
 * Resolves the mode first so the environment is consulted once, then reports
 * the fact captured at that read — never re-consulting `window`, which would
 * clobber the memo and make this answer depend on call order.
 */
export function hasAuthorityOverride(): boolean {
	getAuthorityMode();
	return isNativeShell() && overrideInEffect;
}

/**
 * Test-only mode control.
 *   - `__setAuthorityModeForTests("native-authority")` pins the mode and stops
 *     the environment from being consulted.
 *   - `__setAuthorityModeForTests(null)` clears the pin so the next read
 *     re-consults the environment (mirroring a fresh process).
 */
export function __setAuthorityModeForTests(mode: AuthorityMode | null): void {
	if (mode === null) {
		forced = null;
		overrideInEffect = false;
		envRead = false;
		testPinned = false;
		return;
	}
	forced = mode;
	overrideInEffect = false;
	envRead = true;
	testPinned = true;
}

/** True while a test has pinned the mode. Used only to keep tests honest. */
export function __isAuthorityPinnedForTests(): boolean {
	return testPinned;
}
