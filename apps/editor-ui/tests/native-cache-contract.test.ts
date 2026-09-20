/**
 * tests/native-cache-contract.test.ts
 *
 * Native frame-cache contract (plan V2 Phase 8: cache stats/invalidation).
 *
 * THE CONTRACT:
 *   - stats/clear/setCapacity/invalidate/tier issue the literals
 *     `octavius_cache_stats/clear/set_capacity/invalidate/tier` with camelCase
 *     args (capacity/timeMs);
 *   - off-shell every leg resolves null and issues nothing.
 *   - SCOPE NOTE: the TS bake-scheduler cache bar stays the visible cache UI;
 *     these legs expose the native cache for diagnostics and the future
 *     native-cache bar. No dual-write incoherence: both caches invalidate on
 *     the same content edits (dispatch_content clears natively; bake
 *     invalidation clears locally).
 *
 * TDD: written BEFORE the client exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-cache-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeCacheClient,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-cache-client";

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

function recordingInvoke(calls: Call[], result: unknown = null): NativeInvoke {
	return <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve(result as unknown as T);
	};
}

test("stats/clear issue their literals with no arguments", async () => {
	const calls: Call[] = [];
	const client = createNativeCacheClient(recordingInvoke(calls, { frames: 3 }));

	assert.deepEqual(await client.stats(), { frames: 3 });
	await client.clear();
	assert.deepEqual(
		calls.map((c) => c.command),
		["octavius_cache_stats", "octavius_cache_clear"],
	);
});

test("setCapacity/invalidate/tier send camelCase args", async () => {
	const calls: Call[] = [];
	const client = createNativeCacheClient(recordingInvoke(calls, "hot"));

	await client.setCapacity(120);
	await client.invalidate(1500);
	assert.equal(await client.tier(1500), "hot");
	assert.deepEqual(calls, [
		{ command: "octavius_cache_set_capacity", args: { capacity: 120 } },
		{ command: "octavius_cache_invalidate", args: { fromMs: 1500 } },
		{ command: "octavius_cache_tier", args: { timeMs: 1500 } },
	]);
});

test("off-shell every leg resolves null and issues nothing", async () => {
	const calls: Call[] = [];
	const client = createNativeCacheClient(() => null);

	assert.equal(await client.stats(), null);
	assert.equal(await client.clear(), null);
	assert.equal(await client.setCapacity(1), null);
	assert.equal(await client.invalidate(0), null);
	assert.equal(await client.tier(0), null);
	assert.equal(calls.length, 0);
});
