/**
 * tests/native-save-ordering.test.ts
 *
 * TL-D14 / B1: project Save must run behind the native command mailbox.
 *
 * THE DEFECT: `nativePersistenceClient.saveProject/saveCurrentProject` invoked
 * Tauri directly, bypassing the mailbox that serializes every editor command.
 * A Save pressed while edits were still queued could serialize a native store
 * that was missing the newest edits (the saved file is a snapshot of the store
 * at IPC time).
 *
 * THE CONTRACT (verified in command-mailbox.ts, not assumed): the discrete
 * queue is strict FIFO, and a critical entry raises the barrier epoch so
 * earlier interactive slots flush first. Enqueuing Save as critical therefore
 * guarantees every command dispatched before it has settled before the save
 * IPC runs.
 *
 * RUN: node --import tsx --test tests/native-save-ordering.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeContentRouter,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-content-driver";
import {
	createNativePersistenceClient,
	type PersistenceOrdering,
} from "../src/features/editor/bridge/native-persistence-client";
import { setPlayhead } from "../src/features/editor/engine/commands";

function deferred<T = void>() {
	let resolve!: (value: T) => void;
	const promise = new Promise<T>((res) => {
		resolve = res;
	});
	return { promise, resolve };
}

test("a persistence operation runs only after earlier commands settle (FIFO, not preemptive)", async () => {
	const gate = deferred<void>();
	const log: string[] = [];
	const invoke: NativeInvoke = <T>(command: string) => {
		if (command === "octavius_dispatch") {
			return gate.promise.then(() => {
				log.push("dispatch:settled");
				return true as T;
			});
		}
		log.push(`persistence:${command}`);
		return Promise.resolve({ path: "p", bytes: 1 } as T);
	};
	const router = createNativeContentRouter(invoke);

	// An earlier editor command is in flight...
	const dispatched = router.dispatch(setPlayhead(100));
	// ...when Save is requested. Critical priority must NOT overtake it.
	const save = router.enqueuePersistence(() =>
		invoke("octavius_project_save_current"),
	);

	await Promise.resolve();
	await Promise.resolve();
	assert.deepEqual(log, [], "save must not run while an earlier command is in flight");

	gate.resolve();
	await dispatched;
	await save;
	assert.deepEqual(log, [
		"dispatch:settled",
		"persistence:octavius_project_save_current",
	]);
});

test("Save goes through the ordering hook instead of invoking directly", async () => {
	const order: string[] = [];
	const calls: string[] = [];
	const ordering: PersistenceOrdering = async (operation) => {
		order.push("ordered:start");
		const value = await operation();
		order.push("ordered:end");
		return value;
	};
	const client = createNativePersistenceClient(
		<T,>(command: string) => {
			calls.push(command);
			return Promise.resolve({ path: "p", bytes: 7 } as unknown as T);
		},
		ordering,
	);

	assert.deepEqual(await client.saveProject("token"), { path: "p", bytes: 7 });
	assert.deepEqual(order, ["ordered:start", "ordered:end"]);
	assert.deepEqual(calls, ["octavius_project_save"]);

	order.length = 0;
	await client.saveCurrentProject();
	assert.deepEqual(order, ["ordered:start", "ordered:end"]);
	assert.deepEqual(calls, ["octavius_project_save", "octavius_project_save_current"]);
});

test("a saturated mailbox surfaces as a Save rejection, never a silent success", async () => {
	const ordering: PersistenceOrdering = () =>
		Promise.reject(new Error("command mailbox saturated (critical, capacity=8)"));
	const client = createNativePersistenceClient(
		<T,>() => Promise.resolve(true as unknown as T),
		ordering,
	);

	await assert.rejects(() => client.saveProject("token"), /saturated/);
	await assert.rejects(() => client.saveCurrentProject(), /saturated/);
});
