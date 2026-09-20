/**
 * bridge/native-cache-client.ts
 *
 * Native frame-cache surface (plan V2 Phase 8: cache stats/invalidation).
 *
 * WHAT THIS IS
 * ------------
 * Injectable client over the EXISTING cache endpoints (`octavius_cache_stats/
 * clear/set_capacity/invalidate/tier` in apps/desktop/src-tauri/src/lib.rs):
 * the 60-frame FIFO RGBA cache with tiers + revision invalidation.
 *
 * SCOPE NOTE: the TS bake-scheduler cache bar stays the visible cache UI.
 * These legs expose the native cache for diagnostics and the future native
 * cache bar. Coherence rule (both sides already follow it): content edits
 * invalidate everything (dispatch_content clears natively; bake invalidation
 * clears locally) — never per-frame base64 on cache hits.
 *
 * CONVENTIONS: gate-visible literals, off-shell nulls, rejections propagate.
 * `from_ms`/`time_ms` on Rust arrive as camelCase `fromMs`/`timeMs`.
 */

import { invokeNative } from "./native-event-bridge";

/** The injectable IPC entry point, so the client is testable without Tauri. */
export type NativeInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

/** `CacheStats` wire shape (opaque to the UI; passed through verbatim). */
export type NativeCacheStats = Record<string, unknown>;

/**
 * Routes cache intents to the native engine.
 *
 * Pure with respect to app state — display decisions belong to the future
 * native cache bar, not to this client.
 */
export interface NativeCacheClient {
	/** Current cache statistics. */
	stats(): Promise<NativeCacheStats | null>;
	/** Drop all coverage (Rust returns unit). */
	clear(): Promise<null>;
	/** Resize the FIFO; returns fresh stats. */
	setCapacity(capacity: number): Promise<NativeCacheStats | null>;
	/** Invalidate coverage at/after `fromMs` (Rust returns unit). */
	invalidate(fromMs: number): Promise<null>;
	/** Coverage tier at `timeMs` ("baked" | "cached" | "uncached"). */
	tier(timeMs: number): Promise<string | null>;
}

/**
 * Build the client over an injectable `invoke`.
 *
 * Literals stay directly inside the invoke calls: the bridge-wiring gate
 * scans source text for `invoke("<command>")`.
 */
export function createNativeCacheClient(invoke: NativeInvoke): NativeCacheClient {
	const settle = <T>(pending: Promise<T> | null): Promise<T | null> =>
		pending ?? Promise.resolve(null);

	return {
		stats: () => settle(invoke<NativeCacheStats>("octavius_cache_stats")),

		clear: () => settle(invoke<null>("octavius_cache_clear")),

		setCapacity: (capacity: number) =>
			settle(invoke<NativeCacheStats>("octavius_cache_set_capacity", { capacity })),

		invalidate: (fromMs: number) =>
			settle(invoke<null>("octavius_cache_invalidate", { fromMs })),

		tier: (timeMs: number) =>
			settle(invoke<string>("octavius_cache_tier", { timeMs })),
	};
}

/** The client bound to the real IPC entry point. */
export const nativeCacheClient: NativeCacheClient =
	createNativeCacheClient(invokeNative);
