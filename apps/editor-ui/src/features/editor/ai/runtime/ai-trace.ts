/**
 * Webview half of the AI trace.
 *
 * WHY: the native gateway already emitted one line per stream, but only to
 * `println!`, which a console-less Windows GUI process discards — and the part
 * that decides whether a query ever reaches the provider (the planner, the
 * tool-capability probe, the per-step token accounting) happens entirely in
 * the webview, where the native side cannot see it. So the two halves were
 * both invisible, and a run that sat in "Thinking…" with no output produced no
 * evidence at all.
 *
 * These lines are forwarded to the SAME `ai-trace.log` the native side writes
 * (`octavius_ai_trace`), so one file holds the whole story in order, tagged
 * `webview` vs `native` and correlatable by `run` / `gen` / `req`.
 *
 * Design rules, deliberately narrow so the log stays readable:
 *   - event names are stable and greppable; `detail` is `k=v` pairs
 *   - NEVER message text, prompt content, or tool arguments
 *   - never a throw: tracing must not be able to break a run
 */

/** Ring buffer size for the in-memory mirror (dumpable from devtools). */
const RING_MAX = 500;

type Entry = { t: string; event: string; detail: string };

const ring: Entry[] = [];

/** Monotonic ms since module load, for intra-session ordering. */
const epoch = Date.now();

function stamp(): string {
	return new Date().toISOString();
}

function push(event: string, detail: string): void {
	ring.push({ t: stamp(), event, detail });
	if (ring.length > RING_MAX) ring.shift();
}

/** Native invoke, resolved lazily so this module never depends on Tauri. */
function invoke(command: string, args?: Record<string, unknown>): unknown {
	try {
		const scope = globalThis as unknown as {
			__TAURI_INTERNALS__?: {
				invoke?: (c: string, a?: unknown) => Promise<unknown>;
			};
		};
		const fn = scope.__TAURI_INTERNALS__?.invoke;
		return fn ? fn(command, args) : null;
	} catch {
		return null;
	}
}

/**
 * Emit one trace line. `detail` should already be a compact `k=v` string.
 *
 * Fire-and-forget: the native append is awaited nowhere, so a slow or missing
 * IPC channel can never delay a step.
 */
export function aiTrace(event: string, detail: string): void {
	push(event, detail);
	// Console mirror first so devtools shows it even outside Tauri.
	if (typeof console !== "undefined") {
		console.log(`[ai] ${event}  ${detail}`);
	}
	const result = invoke("octavius_ai_trace", { event, detail });
	if (result && typeof (result as Promise<string>).catch === "function") {
		(result as Promise<string>).catch(() => undefined);
	}
}

/** `k=v k=v` builder — keeps call sites free of template-literal noise. */
export function kv(
	pairs: Record<string, string | number | boolean | null | undefined>,
): string {
	const out: string[] = [];
	for (const [key, value] of Object.entries(pairs)) {
		if (value === null || value === undefined) continue;
		out.push(`${key}=${String(value).replace(/\s+/g, "_")}`);
	}
	return out.join(" ");
}

/** Byte size of a JSON-serializable value, or -1 when it cannot be measured. */
export function byteSize(value: unknown): number {
	try {
		return JSON.stringify(value)?.length ?? -1;
	} catch {
		return -1;
	}
}

/** Ask the native side where the log file is (for surfacing in the UI). */
export function aiTracePath(): Promise<string | null> {
	const result = invoke("octavius_ai_trace_path") as Promise<string> | null;
	return result && typeof result.catch === "function"
		? result.catch(() => null)
		: Promise.resolve(null);
}

/** Everything traced this session — pasteable into a bug report. */
export function aiTraceDump(): string {
	return ring
		.map((e) => `${e.t}  webview  TRACE ${e.event}  ${e.detail}`)
		.join("\n");
}

/**
 * Expose the dump on `window` so it is reachable without a rebuild:
 *   `__octaviusAiTrace.dump()`   → the session's lines
 *   `__octaviusAiTrace.path()`   → the log file location
 */
if (typeof window !== "undefined") {
	(window as unknown as Record<string, unknown>).__octaviusAiTrace = {
		dump: aiTraceDump,
		path: aiTracePath,
		mark: (label: string) =>
			aiTrace("manual-mark", kv({ label, since_load_ms: Date.now() - epoch })),
	};
}
