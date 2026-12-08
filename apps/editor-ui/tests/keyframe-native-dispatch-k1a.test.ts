/**
 * tests/keyframe-native-dispatch-k1a.test.ts
 *
 * K1a — the frontend half of K1.
 *
 * THE ALLEGATION (register §2.3): one user keyframe edit reached the native
 * store TWICE — once as a whole-track `SET_KEYFRAME_TRACK` through the dispatch
 * facade (native write #1) and again through the per-key `octavius_keyframe_*`
 * endpoint (native write #2) — costing two native undo entries.
 *
 * This test asserts the invariant that closes that allegation: under native
 * authority, ONE per-key edit produces EXACTLY ONE native mutation, and never a
 * facade whole-track dispatch.
 *
 * WHAT THIS DOES NOT PROVE: that one native mutation costs one history entry.
 * That is K1b (the Tauri IPC history-depth test), which needs Cargo. A passing
 * K1a establishes the frontend dispatch invariant only — not end-to-end undo
 * behaviour.
 *
 * INTERCEPTION POINT: `window.__TAURI_INTERNALS__.invoke`, the real boundary
 * `invokeNative` delegates to. `nativeContentRouter` captures the *function*
 * at import, but that function reads `window` on every call, so installing the
 * stub before the ops run is sufficient — and it catches every native command
 * regardless of which module issued it.
 *
 * SENSITIVITY: each case asserts the TOTAL recorded call count is 1, not merely
 * that the expected command appears. An extra invocation introduced inside
 * `mirrorKeyframeOp` would therefore fail these tests.
 *
 * RUN: node --import tsx --test tests/keyframe-native-dispatch-k1a.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import * as React from "react";
import { renderToString } from "react-dom/server";

import { useKeyframeStore } from "../src/features/editor/store/use-keyframe-store";

interface RecordedCall {
	command: string;
	args?: Record<string, unknown>;
}

const calls: RecordedCall[] = [];

// Install the fake native shell BEFORE any op runs. `isNativeShell()` and
// `invokeNative` both read this object at call time, so no module-init ordering
// hazard exists — but installing it up front keeps that explicit.
(globalThis as unknown as { window: unknown }).window = {
	__TAURI_INTERNALS__: {
		invoke: (command: string, args?: Record<string, unknown>) => {
			calls.push({ command, args });
			return Promise.resolve(true);
		},
		transformCallback: () => 1,
		unregisterCallback: () => undefined,
	},
};

/**
 * Capture the hook's stable callbacks. Every callback is `useCallback(fn, [])`
 * and reads module-level state, so one render is enough to obtain them.
 */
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

/** Let the mailbox pump and the fire-and-forget mirror settle. */
function flush(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

function commands(): string[] {
	return calls.map((c) => c.command);
}

function facadeDispatches(): RecordedCall[] {
	return calls.filter((c) => c.command === "octavius_dispatch");
}

function keyframeMutations(): RecordedCall[] {
	return calls.filter((c) => c.command.startsWith("octavius_keyframe_"));
}

/** The whole-track command the facade would carry, if it were used. */
function facadeWholeTrackDispatches(): RecordedCall[] {
	return facadeDispatches().filter((c) => {
		const payload = c.args?.command as { type?: unknown } | undefined;
		return payload?.type === "SET_KEYFRAME_TRACK";
	});
}

/**
 * Seed one keyframe and return its id. The id is read back from the recorded
 * native `add` call, which also proves the per-key leg carries the id the TS
 * engine minted rather than a second, independently-built one.
 */
async function seedKeyframe(clipId: string, property: string): Promise<string> {
	const store = requireOps();
	calls.length = 0;
	store.addKeyframe(clipId, property as never, 0, 100, "linear");
	await flush();
	const added = keyframeMutations();
	assert.equal(added.length, 1, `seeding ${clipId} must emit one native add`);
	const id = added[0].args?.keyframeId;
	assert.equal(typeof id, "string", "native add must carry a keyframeId");
	return id as string;
}

test("add: one edit emits exactly one native mutation, no facade dispatch", async () => {
	const clipId = "k1a-add";
	calls.length = 0;

	requireOps().addKeyframe(clipId, "opacity" as never, 250, 100, "linear");
	await flush();

	assert.deepEqual(commands(), ["octavius_keyframe_add"], "exactly one native call");
	assert.equal(facadeDispatches().length, 0, "no facade dispatch for a per-key edit");
});

test("remove: one edit emits exactly one native mutation, no facade dispatch", async () => {
	const clipId = "k1a-remove";
	const id = await seedKeyframe(clipId, "opacity");

	calls.length = 0;
	requireOps().removeKeyframe(clipId, "opacity" as never, id);
	await flush();

	assert.deepEqual(commands(), ["octavius_keyframe_remove"], "exactly one native call");
	assert.equal(facadeDispatches().length, 0, "no facade dispatch for a per-key edit");
});

test("move: one edit emits exactly one native mutation, no facade dispatch", async () => {
	const clipId = "k1a-move";
	const id = await seedKeyframe(clipId, "opacity");

	calls.length = 0;
	requireOps().moveKeyframe(clipId, "opacity" as never, id, 900);
	await flush();

	assert.deepEqual(commands(), ["octavius_keyframe_move"], "exactly one native call");
	assert.equal(facadeDispatches().length, 0, "no facade dispatch for a per-key edit");
});

test("update value: one edit emits exactly one native mutation, no facade dispatch", async () => {
	const clipId = "k1a-update-value";
	const id = await seedKeyframe(clipId, "opacity");

	calls.length = 0;
	requireOps().updateKeyframeValue(clipId, "opacity" as never, id, 42);
	await flush();

	assert.deepEqual(commands(), ["octavius_keyframe_update"], "exactly one native call");
	assert.equal(facadeDispatches().length, 0, "no facade dispatch for a per-key edit");
});

test("update interpolation: one edit emits exactly one native mutation, no facade dispatch", async () => {
	const clipId = "k1a-update-interp";
	const id = await seedKeyframe(clipId, "opacity");

	calls.length = 0;
	requireOps().updateInterpolation(clipId, "opacity" as never, id, "easeIn" as never);
	await flush();

	assert.deepEqual(commands(), ["octavius_keyframe_update"], "exactly one native call");
	assert.equal(facadeDispatches().length, 0, "no facade dispatch for a per-key edit");
});

test("no per-key op ever crosses the whole-track facade path", async () => {
	// Requirement 5 stated as one assertion across all five legs, so a future
	// leg that silently reverts to the facade path fails here even if its own
	// case is edited.
	const clipId = "k1a-no-facade";
	const id = await seedKeyframe(clipId, "opacity");
	const store = requireOps();

	const runs: Array<() => void> = [
		() => store.addKeyframe(clipId, "scale" as never, 10, 1, "linear"),
		() => store.moveKeyframe(clipId, "opacity" as never, id, 500),
		() => store.updateKeyframeValue(clipId, "opacity" as never, id, 7),
		() => store.updateInterpolation(clipId, "opacity" as never, id, "easeOut" as never),
		() => store.removeKeyframe(clipId, "opacity" as never, id),
	];

	for (const run of runs) {
		calls.length = 0;
		run();
		await flush();
		assert.equal(
			facadeWholeTrackDispatches().length,
			0,
			"a per-key edit must never emit a facade SET_KEYFRAME_TRACK",
		);
		assert.equal(
			keyframeMutations().length,
			1,
			"each per-key edit must emit exactly one per-key native mutation",
		);
	}
});
