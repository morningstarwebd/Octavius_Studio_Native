/**
 * tests/editor-storage-save-notice.test.ts
 *
 * TL / B2: autosave failures are surfaced as ONE notice per failure streak
 * (and one on recovery), and save-result listeners can never break autosave.
 *
 * RUN: node --import tsx --test tests/editor-storage-save-notice.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	autosaveNoticeFor,
	saveProjectToStorage,
	stateToFlushOnUnload,
	subscribeProjectSaveResult,
} from "../src/features/editor/layout/editor-storage";
import { createEmptyProject } from "../src/features/editor/engine/engine-core";

test("one notice per failure streak, one on recovery", () => {
	let healthy = true;
	const notices: Array<string | null> = [];
	for (const ok of [true, true, false, false, false, true, true]) {
		const next = autosaveNoticeFor(
			healthy,
			ok ? { ok: true } : { ok: false, error: new Error("quota exceeded") },
		);
		healthy = next.healthy;
		notices.push(next.notice);
	}
	assert.deepEqual(notices, [null, null, "failed", null, null, "recovered", null]);
});

test("save results are published and a throwing listener cannot break autosave", () => {
	const seen: boolean[] = [];
	const unsub = subscribeProjectSaveResult((result) => {
		seen.push(result.ok);
		throw new Error("listener bug"); // must be contained by the publisher
	});

	const original = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
	const data = new Map<string, string>();
	Object.defineProperty(globalThis, "localStorage", {
		value: {
			get length() { return data.size; },
			clear: () => data.clear(),
			getItem: (k: string) => data.get(k) ?? null,
			key: () => null,
			removeItem: (k: string) => { data.delete(k); },
			setItem: (k: string, v: string) => { data.set(k, String(v)); },
		} as Storage,
		configurable: true,
	});
	try {
		const result = saveProjectToStorage(createEmptyProject());
		assert.equal(result.ok, true);
		assert.deepEqual(seen, [true]);
	} finally {
		unsub();
		if (original) Object.defineProperty(globalThis, "localStorage", original);
		else delete (globalThis as { localStorage?: Storage }).localStorage;
	}
});

test("the unload flush persists the last VISIBLE playhead", () => {
	const project = { name: "p", ui: { playheadTime: 900 } };
	// Nothing pending and the playhead is unchanged: no write.
	assert.equal(stateToFlushOnUnload(null, project, 900), null);
	// Nothing pending but the playhead moved: one final write of live state.
	assert.equal(stateToFlushOnUnload(null, project, 100), project);
	// A pending edit carries the live playhead, not the edit-time one.
	const pending = { name: "p", ui: { playheadTime: 100 } };
	assert.deepEqual(stateToFlushOnUnload(pending, project, 100), {
		name: "p",
		ui: { playheadTime: 900 },
	});
	// A pending edit already at the live playhead is saved unchanged.
	const current = { name: "p", ui: { playheadTime: 900 } };
	assert.equal(stateToFlushOnUnload(current, project, 0), current);
});
