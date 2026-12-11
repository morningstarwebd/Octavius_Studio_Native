/**
 * tests/keyframe-native-failure-ea05.test.ts
 *
 * EA-05 — a failed per-key native mirror must not leave the optimistic
 * local keyframe track showing an edit Rust never accepted.
 *
 * Recovery under test: previous-track rollback guarded by object identity
 * (see rollbackKeyframeTrack in use-keyframe-store.ts). A late failure from
 * an older op must never overwrite a newer successful edit.
 *
 * Harness mirrors keyframe-native-dispatch-k1a.test.ts: fake Tauri internals
 * installed on `window`, hook callbacks captured via one render.
 *
 * RUN: node --import tsx --test tests/keyframe-native-failure-ea05.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import * as React from "react";
import { renderToString } from "react-dom/server";

import { useKeyframeStore } from "../src/features/editor/store/use-keyframe-store";

type InvokeHandler = (
	command: string,
	args?: Record<string, unknown>,
) => Promise<unknown>;

let handler: InvokeHandler = () => Promise.resolve(true);
const calls: Array<{ command: string; args?: Record<string, unknown> }> = [];

(globalThis as unknown as { window: unknown }).window = {
	__TAURI_INTERNALS__: {
		invoke: (command: string, args?: Record<string, unknown>) => {
			calls.push({ command, args });
			return handler(command, args);
		},
		transformCallback: () => 1,
		unregisterCallback: () => undefined,
	},
};

type KeyframeOps = ReturnType<typeof useKeyframeStore>;
let ops: KeyframeOps | null = null;

function Probe(): null {
	ops = useKeyframeStore();
	return null;
}

renderToString(React.createElement(Probe));

function requireOps(): KeyframeOps {
	assert.ok(ops, "useKeyframeStore() must have produced callbacks");
	return ops;
}

function flush(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

/** Capture console.error (the mirror failure reporter) for one test. */
function captureErrors(): { errors: unknown[][]; restore: () => void } {
	const errors: unknown[][] = [];
	const original = console.error;
	console.error = (...args: unknown[]) => {
		errors.push(args);
	};
	return {
		errors,
		restore: () => {
			console.error = original;
		},
	};
}

async function seedKeyframe(clipId: string, property: string, value: number): Promise<string> {
	const store = requireOps();
	handler = () => Promise.resolve(true);
	calls.length = 0;
	store.addKeyframe(clipId, property as never, 0, value, "linear");
	await flush();
	const added = calls.filter((c) => c.command === "octavius_keyframe_add");
	assert.equal(added.length, 1, `seeding ${clipId} must emit one native add`);
	const id = added[0].args?.keyframeId;
	assert.equal(typeof id, "string");
	return id as string;
}

test("EA-05: successful native update retains the local edit", async () => {
	const clipId = "ea05-ok";
	const id = await seedKeyframe(clipId, "opacity", 100);
	handler = () => Promise.resolve(true);

	requireOps().updateKeyframeValue(clipId, "opacity" as never, id, 42);
	await flush();

	assert.equal(
		requireOps().getTrack(clipId, "opacity" as never)?.keyframes[0]?.value,
		42,
		"applied edit stays",
	);
});

test("EA-05: native false restores the previous local track", async () => {
	const clipId = "ea05-false";
	const id = await seedKeyframe(clipId, "opacity", 100);
	const cap = captureErrors();
	try {
		handler = () => Promise.resolve(false);
		requireOps().updateKeyframeValue(clipId, "opacity" as never, id, 42);
		// Optimistic first: the edit shows before the native leg settles.
		assert.equal(requireOps().getTrack(clipId, "opacity" as never)?.keyframes[0]?.value, 42);
		await flush();

		assert.equal(
			requireOps().getTrack(clipId, "opacity" as never)?.keyframes[0]?.value,
			100,
			"declined edit is rolled back to the previous value",
		);
		assert.equal(cap.errors.length, 1, "failure reported exactly once");
		assert.match(String(cap.errors[0][0]), /keyframe-update/);
	} finally {
		cap.restore();
	}
});

test("EA-05: rejected native dispatch restores the previous local track", async () => {
	const clipId = "ea05-reject";
	const id = await seedKeyframe(clipId, "opacity", 100);
	const cap = captureErrors();
	try {
		handler = () => Promise.reject(new Error("ipc down"));
		requireOps().updateKeyframeValue(clipId, "opacity" as never, id, 42);
		await flush();

		assert.equal(
			requireOps().getTrack(clipId, "opacity" as never)?.keyframes[0]?.value,
			100,
			"rejected edit is rolled back",
		);
		assert.equal(cap.errors.length, 1, "rejection reported exactly once");
	} finally {
		cap.restore();
	}
});

test("EA-05: in-shell null (not sent) restores the previous local track", async () => {
	const clipId = "ea05-null";
	const id = await seedKeyframe(clipId, "opacity", 100);
	const cap = captureErrors();
	try {
		handler = () => Promise.resolve(null);
		requireOps().updateKeyframeValue(clipId, "opacity" as never, id, 42);
		await flush();

		assert.equal(
			requireOps().getTrack(clipId, "opacity" as never)?.keyframes[0]?.value,
			100,
			"null outcome is a failure in-shell and rolls back",
		);
		assert.equal(cap.errors.length, 1);
	} finally {
		cap.restore();
	}
});

test("EA-05: a declined remove restores the removed keyframe", async () => {
	const clipId = "ea05-remove";
	const id = await seedKeyframe(clipId, "opacity", 100);
	const cap = captureErrors();
	try {
		handler = () => Promise.resolve(false);
		requireOps().removeKeyframe(clipId, "opacity" as never, id);
		await flush();

		const track = requireOps().getTrack(clipId, "opacity" as never);
		assert.equal(track?.keyframes.length, 1, "keyframe is back after declined removal");
		assert.equal(track?.keyframes[0]?.id, id);
	} finally {
		cap.restore();
	}
});

test("EA-05: a late failure from an older rapid edit never overwrites a newer successful edit", async () => {
	const clipId = "ea05-rapid";
	const id = await seedKeyframe(clipId, "opacity", 100);
	const cap = captureErrors();

	// First update's native leg stays pending; the second update applies
	// locally on top and its leg resolves true. Only then does the first
	// leg reject — its rollback must stand down (identity guard).
	const deferred: { reject: ((e: unknown) => void) | null } = { reject: null };
	let first = true;
	handler = () => {
		if (first) {
			first = false;
			return new Promise((_resolve, reject) => {
				deferred.reject = reject;
			});
		}
		return Promise.resolve(true);
	};

	try {
		const store = requireOps();
		store.updateKeyframeValue(clipId, "opacity" as never, id, 200);
		store.updateKeyframeValue(clipId, "opacity" as never, id, 300);
		await flush();
		assert.equal(
			store.getTrack(clipId, "opacity" as never)?.keyframes[0]?.value,
			300,
			"newer optimistic edit is in place",
		);

		deferred.reject?.(new Error("late ipc failure"));
		await flush();

		assert.equal(
			store.getTrack(clipId, "opacity" as never)?.keyframes[0]?.value,
			300,
			"stale recovery must not overwrite the newer successful edit",
		);
		assert.equal(cap.errors.length, 1, "the late failure is still reported once");
	} finally {
		cap.restore();
		handler = () => Promise.resolve(true);
	}
});
