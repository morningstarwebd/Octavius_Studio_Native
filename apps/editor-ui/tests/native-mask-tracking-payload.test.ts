/**
 * tests/native-mask-tracking-payload.test.ts
 *
 * Wire contract for `octavius_track_mask` (regression guard).
 *
 * Tauri matches command arguments by the Rust parameter name. The shell
 * command is `octavius_track_mask(state, payload: Value)`, so the client MUST
 * send `{ payload: { ... } }`. Sending a flat object fails with
 * "missing required key payload" before any tracking runs.
 *
 * RUN: node --import tsx --test tests/native-mask-tracking-payload.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeMaskTrackingClient,
	MASK_TRACK_PROGRESS_EVENT,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-mask-tracking-client";

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

function recordingInvoke(calls: Call[]): NativeInvoke {
	return <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve({ keyframes: [], lastTrackedFrame: -1, lostReason: null } as unknown as T);
	};
}

test("trackMask sends the request under the `payload` key", async () => {
	const calls: Call[] = [];
	const client = createNativeMaskTrackingClient(recordingInvoke(calls));

	await client.trackMask({
		clipId: "clip-1",
		maskId: "mask-1",
		timesMs: [0, 16.7, 33.3],
		sourceStartMs: 1200,
		sourceRate: 1,
		method: "position",
	});

	assert.equal(calls.length, 1);
	const [{ command, args }] = calls;
	assert.equal(command, "octavius_track_mask");
	assert.ok(args, "args are required");

	// The regression: Tauri rejects a flat object as "missing required key payload".
	assert.ok("payload" in args, "argument object must contain `payload`");
	assert.equal(args.clipId, undefined, "no flat arguments besides `payload`");

	const payload = args.payload as Record<string, unknown>;
	assert.equal(payload.clipId, "clip-1");
	assert.equal(payload.maskId, "mask-1");
	assert.deepEqual(payload.timesMs, [0, 16.7, 33.3]);
	assert.equal(payload.sourceStartMs, 1200);
	assert.equal(payload.sourceRate, 1);
	assert.equal(payload.method, "position");
	assert.equal(typeof payload.requestId, "string");
	assert.ok((payload.requestId as string).length > 0);
});

test("trackMask defaults to the position-scale-rotation method", async () => {
	const calls: Call[] = [];
	const client = createNativeMaskTrackingClient(recordingInvoke(calls));

	await client.trackMask({ clipId: "c", maskId: "m", timesMs: [0, 16] });

	const payload = calls[0]?.args?.payload as Record<string, unknown>;
	assert.equal(payload.method, "position-scale-rotation");
});

test("the progress event constant is the shell's exact octavius:// wire name", () => {
	assert.equal(MASK_TRACK_PROGRESS_EVENT, "octavius://mask-track-progress");
});

test("a progress callback subscribes to that event and accepts only its own request id", async () => {
	const priorWindow = (globalThis as { window?: unknown }).window;
	const invokes: Call[] = [];
	const hooks: { deliver?: (data: unknown) => void } = {};
	const internals = {
		invoke: <T>(command: string, args?: Record<string, unknown>) => {
			invokes.push({ command, args });
			if (command === "plugin:event|listen") return Promise.resolve(7 as T);
			if (command === "plugin:event|unlisten") return Promise.resolve(true as T);
			return Promise.resolve({
				keyframes: [],
				lastTrackedFrame: -1,
				lostReason: null,
			} as unknown as T);
		},
		transformCallback: (cb: (data: unknown) => void) => {
			hooks.deliver = cb;
			return 42;
		},
		unregisterCallback: () => {},
	};
	(globalThis as { window?: unknown }).window = { __TAURI_INTERNALS__: internals };

	try {
		const calls: Call[] = [];
		const client = createNativeMaskTrackingClient(recordingInvoke(calls));
		const progress: Array<[number, number]> = [];
		await client.trackMask(
			{ clipId: "clip-1", maskId: "mask-1", timesMs: [0] },
			(done, total) => progress.push([done, total]),
		);

		const listen = invokes.find((call) => call.command === "plugin:event|listen");
		assert.ok(listen, "a progress callback must register a native listener");
		assert.equal(listen.args?.event, "octavius://mask-track-progress");
		assert.deepEqual(listen.args?.target, { kind: "Any" });

		const payload = calls[0]?.args?.payload as Record<string, unknown>;
		assert.ok(hooks.deliver, "the bridge must register a JS callback");
		hooks.deliver({
			event: "octavius://mask-track-progress",
			payload: { requestId: payload.requestId, done: 3, total: 4 },
			id: 7,
		});
		assert.deepEqual(progress, [[3, 4]], "this pass's progress must be forwarded");

		hooks.deliver({
			event: "octavius://mask-track-progress",
			payload: { requestId: "another-pass", done: 9, total: 9 },
			id: 7,
		});
		assert.deepEqual(progress, [[3, 4]], "another pass's progress must be ignored");
	} finally {
		if (priorWindow === undefined) {
			delete (globalThis as { window?: unknown }).window;
		} else {
			(globalThis as { window?: unknown }).window = priorWindow;
		}
	}
});
