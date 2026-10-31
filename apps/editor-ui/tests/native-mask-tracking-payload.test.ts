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
