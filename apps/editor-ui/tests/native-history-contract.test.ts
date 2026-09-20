/**
 * tests/native-history-contract.test.ts
 *
 * Native history-authority contract (plan V2 Phase 3 cutover: Rust owns
 * undo/redo; TS becomes view-only in the shell).
 *
 * THE CONTRACT:
 *   - undo/redo/state/revision issue the literals `octavius_undo`,
 *     `octavius_redo`, `octavius_undo_redo_state`, `octavius_store_revision`;
 *   - undoRedoState maps the Rust snake_case `{can_undo, can_redo}` to the
 *     camelCase snapshot the UI reads;
 *   - off-shell every leg resolves null and issues nothing.
 *
 * TDD: written BEFORE the client exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-history-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeHistoryClient,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-history-client";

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

test("undo/redo issue their literals", async () => {
	const calls: Call[] = [];
	const client = createNativeHistoryClient(recordingInvoke(calls, true));

	assert.equal(await client.undo(), true);
	assert.equal(await client.redo(), true);
	assert.deepEqual(
		calls.map((c) => c.command),
		["octavius_undo", "octavius_redo"],
	);
});

test("undoRedoState maps snake_case to the UI snapshot", async () => {
	const calls: Call[] = [];
	const client = createNativeHistoryClient(
		recordingInvoke(calls, { can_undo: true, can_redo: false }),
	);

	assert.deepEqual(await client.undoRedoState(), {
		canUndo: true,
		canRedo: false,
	});
	assert.deepEqual(calls, [
		{ command: "octavius_undo_redo_state", args: undefined },
	]);
});

test("storeRevision reads the Lock 3 counter", async () => {
	const calls: Call[] = [];
	const client = createNativeHistoryClient(recordingInvoke(calls, 42));

	assert.equal(await client.storeRevision(), 42);
	assert.deepEqual(calls, [
		{ command: "octavius_store_revision", args: undefined },
	]);
});

test("off-shell every leg resolves null and issues nothing", async () => {
	const calls: Call[] = [];
	const client = createNativeHistoryClient(() => null);

	assert.equal(await client.undo(), null);
	assert.equal(await client.redo(), null);
	assert.equal(await client.undoRedoState(), null);
	assert.equal(await client.storeRevision(), null);
	assert.equal(calls.length, 0);
});
