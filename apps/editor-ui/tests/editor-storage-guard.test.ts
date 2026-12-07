import assert from "node:assert/strict";
import { test } from "node:test";
import {
	loadProjectFromStorage,
	saveProjectToStorage,
	PROJECT_STORAGE_KEY,
	PROJECT_STORAGE_BACKUP_KEY,
} from "../src/features/editor/layout/editor-storage";
import { createEmptyProject } from "../src/features/editor/engine/engine-core";

/**
 * F8 durability guard. Kept in its own file: the "unrecoverable" latch is
 * process-wide, and the Node test runner isolates files in separate processes.
 */

function withStorage<T>(impl: Storage, fn: () => T): T {
	const original = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
	Object.defineProperty(globalThis, "localStorage", { value: impl, configurable: true });
	try {
		return fn();
	} finally {
		if (original) Object.defineProperty(globalThis, "localStorage", original);
		else delete (globalThis as { localStorage?: Storage }).localStorage;
	}
}

test("when the recovery copy cannot be written, autosave refuses to overwrite the original", () => {
	const data = new Map<string, string>();
	data.set(PROJECT_STORAGE_KEY, "{corrupt");

	const storage: Storage = {
		get length() { return data.size; },
		clear: () => data.clear(),
		getItem: (k) => data.get(k) ?? null,
		key: (i) => [...data.keys()][i] ?? null,
		removeItem: (k) => { data.delete(k); },
		setItem: (k, v) => {
			if (k === PROJECT_STORAGE_BACKUP_KEY) throw new Error("quota exceeded");
			data.set(k, String(v));
		},
	};

	const originalError = console.error;
	console.error = () => {};
	try {
		withStorage(storage, () => {
			loadProjectFromStorage(); // cannot preserve the unreadable project
			const result = saveProjectToStorage(createEmptyProject());
			assert.equal(result.ok, false, "autosave must refuse while the only copy is unpreserved");
		});
	} finally {
		console.error = originalError;
	}

	assert.equal(data.get(PROJECT_STORAGE_KEY), "{corrupt", "the only copy is never overwritten");
	assert.equal(data.has(PROJECT_STORAGE_BACKUP_KEY), false);
});
