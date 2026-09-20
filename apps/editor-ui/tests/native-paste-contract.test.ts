/**
 * tests/native-paste-contract.test.ts
 *
 * Native paste-authority contract (plan V2 Phase 2 cutover: Rust performs
 * the paste and mints the authoritative ids; TS hydrates via get_project +
 * LOAD_PROJECT instead of constructing clips locally).
 *
 * THE CONTRACT:
 *   - pasteFromClipboard issues the literal `octavius_clipboard_paste` with
 *     camelCase `{ playheadMs }` (explicit store truth — Rust must not read
 *     its lagging playhead);
 *   - a `false` result is a decline (empty native clipboard), not an error;
 *   - off-shell it resolves null and issues nothing (web keeps the local
 *     construction path).
 *
 * TDD: written BEFORE the router leg exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-paste-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeContentRouter,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-content-driver";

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

test("pasteFromClipboard sends the playhead override", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls, true));

	assert.equal(await router.pasteFromClipboard(2500), true);
	assert.deepEqual(calls, [
		{ command: "octavius_clipboard_paste", args: { playheadMs: 2500 } },
	]);
});

test("a false result (empty native clipboard) is a decline, not a throw", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls, false));

	assert.equal(await router.pasteFromClipboard(0), false);
	assert.equal(calls.length, 1);
});

test("off-shell resolves null and issues nothing", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(() => null);

	assert.equal(await router.pasteFromClipboard(100), null);
	assert.equal(calls.length, 0);
});
