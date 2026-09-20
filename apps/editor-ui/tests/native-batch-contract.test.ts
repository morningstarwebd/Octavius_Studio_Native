/**
 * tests/native-batch-contract.test.ts
 *
 * Batch contract (plan V2 Phase 1/2: multi-command gestures must cost ONE native
 * undo entry, mirroring TS beginBatch/endBatch).
 *
 * THE CONTRACT:
 *   - the content router exposes batchBegin/batchEnd/batchCancel issuing the
 *     literals `octavius_batch_begin`, `octavius_batch_end`,
 *     `octavius_batch_cancel` (cancel carries `{ restore: boolean }`);
 *   - menu-bar onPaste wraps its N ADD_CLIP dispatches in a native batch, so a
 *     12-clip paste costs ONE native history entry, not twelve;
 *   - on native failure the batch is cancelled with restore=true (native store
 *     rolls back to pre-paste) and the failure is reported, never silent
 *     (Lock 7); the local TS batch already committed, so the divergence is
 *     explicit and diagnosed, not hidden.
 *
 * TDD: written BEFORE the endpoints exist. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-batch-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	createNativeContentRouter,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-content-driver";

const HERE = dirname(fileURLToPath(import.meta.url));

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

function recordingInvoke(calls: Call[]): NativeInvoke {
	return <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve(undefined as unknown as T);
	};
}

test("the router opens and closes a native batch with command literals", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls));

	await router.batchBegin();
	await router.batchEnd();

	assert.deepEqual(
		calls.map((c) => c.command),
		["octavius_batch_begin", "octavius_batch_end"],
		"batch legs must be source-visible literals for the wiring gate",
	);
});

test("batchCancel carries the restore flag under its own name", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls));

	await router.batchCancel(true);
	await router.batchCancel(false);

	assert.deepEqual(calls[0], {
		command: "octavius_batch_cancel",
		args: { restore: true },
	});
	assert.deepEqual(calls[1], {
		command: "octavius_batch_cancel",
		args: { restore: false },
	});
});

test("outside the shell the batch legs resolve null and issue nothing native", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(() => null);

	assert.equal(await router.batchBegin(), null);
	assert.equal(await router.batchEnd(), null);
	assert.equal(await router.batchCancel(true), null);
	assert.equal(calls.length, 0, "inert off-shell like every other surface");
});

test("menu-bar onPaste wraps its ADD_CLIP loop in a native batch", () => {
	// Static guard (repo site-list idiom): paste builds N clips in a local
	// beginBatch/endBatch; without a native batch each ADD_CLIP would burn its
	// own native history entry and undo would peel the paste one clip at a time.
	const src = readFileSync(
		join(HERE, "../src/features/editor/menu-bar.tsx"),
		"utf8",
	);
	assert.ok(
		src.includes("batchBegin") && src.includes("batchEnd"),
		"menu-bar onPaste must open/close a native batch around its ADD_CLIP loop",
	);
	assert.ok(
		src.includes("batchCancel"),
		"menu-bar onPaste must cancel (restore) the native batch on failure",
	);
});
