/**
 * tests/native-track-forward-selection-contract.test.ts
 *
 * Track Select Forward is authoritative in the native shell. This test drives
 * the REAL `trackForwardSelection` through a stubbed
 * `window.__TAURI_INTERNALS__` (the same IPC seam `invokeNative` uses) and
 * asserts the exact command literal and the camelCase argument names Tauri
 * binds — `originMs`, not the TS-side `originTimeMs`.
 *
 * It also pins the two non-native legs: off-shell the pure TS projection runs
 * with no IPC, and a rejected native call is reported and falls back rather
 * than leaving the user with a stale selection.
 *
 * RUN: node --import tsx --test tests/native-track-forward-selection-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createEmptyProject,
	type Clip,
	type Project,
} from "../src/features/editor/engine/engine-core";
import { trackForwardSelection } from "../src/features/editor/engine/track-forward-selection";

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

type InvokeFn = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

/** `getInternals` checks all three capabilities before it hands back a shell. */
function withInternals(invoke: InvokeFn, run: () => Promise<void>): Promise<void> {
	const holder = globalThis as unknown as { window?: unknown };
	const previous = holder.window;
	holder.window = {
		__TAURI_INTERNALS__: {
			invoke,
			transformCallback: () => 0,
			unregisterCallback: () => undefined,
		},
	};
	const restore = () => {
		if (previous === undefined) delete holder.window;
		else holder.window = previous;
	};
	return Promise.resolve().then(run).finally(restore);
}

function withoutWindow(run: () => Promise<void>): Promise<void> {
	const holder = globalThis as unknown as { window?: unknown };
	const previous = holder.window;
	delete holder.window;
	return Promise.resolve()
		.then(run)
		.finally(() => {
			if (previous !== undefined) holder.window = previous;
		});
}

/** A project whose only forward clip from t=1000 is `vB`. */
function projectWithForwardClips(): Project {
	const state = createEmptyProject();
	const videoTrack = Object.values(state.tracks).find((t) => t.group === "video");
	assert.ok(videoTrack, "the default project must have a video track");
	const clip = (id: string, from: number): Clip => ({
		id,
		type: "video",
		trackId: videoTrack.id,
		name: id,
		display: { from, to: from + 1000 },
		trim: { from: 0, to: 1000 },
		transform: {
			x: 0,
			y: 0,
			scaleX: 1,
			scaleY: 1,
			rotate: 0,
			opacity: 1,
			flipX: false,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
		},
		details: {},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	});
	state.clips = { vA: clip("vA", 0), vB: clip("vB", 1000) };
	state.tracks = {
		...state.tracks,
		[videoTrack.id]: { ...videoTrack, clipIds: ["vA", "vB"] },
	};
	return state;
}

test("native shell issues the literal with camelCase args and returns its ids", async () => {
	const calls: Call[] = [];
	await withInternals(
		(command, args) => {
			calls.push({ command, args });
			return Promise.resolve(["vB", "vC"]);
		},
		async () => {
			const ids = await trackForwardSelection(createEmptyProject(), {
				anchorClipId: "vA",
				originTimeMs: 1500,
				allTracks: true,
			});
			assert.deepEqual(ids, ["vB", "vC"], "the native id set is authoritative");
		},
	);

	assert.deepEqual(calls, [
		{
			command: "octavius_track_forward_selection",
			args: { anchorClipId: "vA", originMs: 1500, allTracks: true },
		},
	]);
	assert.ok(
		!("originTimeMs" in (calls[0].args ?? {})),
		"the Rust command expects originMs, not the TS-side originTimeMs",
	);
});

test("missing args default to originMs 0 and allTracks false on the wire", async () => {
	const calls: Call[] = [];
	await withInternals(
		(command, args) => {
			calls.push({ command, args });
			return Promise.resolve([]);
		},
		async () => {
			await trackForwardSelection(createEmptyProject(), {});
		},
	);

	assert.deepEqual(calls, [
		{
			command: "octavius_track_forward_selection",
			args: { anchorClipId: undefined, originMs: 0, allTracks: false },
		},
	]);
});

test("off-shell selects through the TS projection and never issues IPC", async () => {
	await withoutWindow(async () => {
		const ids = await trackForwardSelection(projectWithForwardClips(), {
			originTimeMs: 1000,
			allTracks: true,
		});
		assert.deepEqual(ids, ["vB"], "the pure projection still selects forward");
	});
});

test("a rejected native call is reported and falls back to the TS projection", async () => {
	const calls: Call[] = [];
	const originalError = console.error;
	console.error = () => {};
	try {
		await withInternals(
			(command, args) => {
				calls.push({ command, args });
				return Promise.reject(new Error("native selection failed"));
			},
			async () => {
				const ids = await trackForwardSelection(projectWithForwardClips(), {
					originTimeMs: 1000,
					allTracks: true,
				});
				assert.deepEqual(ids, ["vB"], "fallback must still produce a selection");
			},
		);
	} finally {
		console.error = originalError;
	}

	assert.equal(calls.length, 1, "the native leg was attempted before falling back");
	assert.equal(calls[0].command, "octavius_track_forward_selection");
});
