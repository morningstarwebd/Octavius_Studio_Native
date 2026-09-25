/**
 * player/native-seek-session.ts
 *
 * The SEEKING interaction state — the missing half of the transport state
 * machine (`PLAYING / PAUSED / SEEKING`).
 *
 * THE PROBLEM
 * -----------
 * A playhead drag issues one native seek per pointer move, and every seek
 * pauses the native transport. While the pointer is still down, older
 * playback ticks and the browser's own rAF playhead clock keep arriving and
 * overwrite the dragged position — the playhead snaps back, and releasing a
 * drag that began during playback leaves the transport paused.
 *
 * THE RULE
 * --------
 * While a seek session is active, the pointer is the temporary authority:
 * stale event ticks and automatic web-clock writes are suppressed, and only
 * command responses (which carry a newer transport sequence) may move the
 * playhead. On release, the session reports whether playback was active when
 * the gesture began, so the caller resumes exactly that state.
 *
 * Standalone on purpose: `live-playhead.ts` and `native-transport-driver.ts`
 * both read this, and neither may import the other without a module cycle.
 */

export interface NativeSeekSession {
	/** True when playback was active at gesture start — resume on release. */
	resumeAfterSeek: boolean;
	/** True when the native driver (not the web path) owns the gesture. */
	native: boolean;
	/** Latest drag target, for the release commit. */
	targetMs: number | null;
}

let current: NativeSeekSession | null = null;

/** Begin a seek gesture. Idempotent — a nested begin keeps the first state. */
export function beginNativeSeekSession(session: {
	resumeAfterSeek: boolean;
	native: boolean;
}): void {
	if (current) return;
	current = { ...session, targetMs: null };
}

/** Record the latest drag target. Dropped when no session is active. */
export function noteNativeSeekTarget(targetMs: number): void {
	if (current) current.targetMs = targetMs;
}

/** End the gesture and return its start state, or `null` when idle. */
export function finishNativeSeekSession(): NativeSeekSession | null {
	const session = current;
	current = null;
	return session;
}

/** True while a drag gesture is in flight. */
export function isNativeSeekSessionActive(): boolean {
	return current !== null;
}

/**
 * True while a NATIVE drag gesture is in flight — the only case where the
 * browser's automatic playhead writes must stand down. A web-only drag
 * keeps legacy behavior bit-identical.
 */
export function isNativeSeekSuppressing(): boolean {
	return current?.native ?? false;
}

/** Test-only reset for gesture state. */
export function __resetNativeSeekSessionForTests(): void {
	current = null;
}
