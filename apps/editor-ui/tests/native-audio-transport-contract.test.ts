/**
 * tests/native-audio-transport-contract.test.ts
 *
 * Native audio-transport contract (plan V2 Phase 9 shell: transport/device
 * output; rack DSP stays parked per E2).
 *
 * THE CONTRACT:
 *   - load/play/pause/seek/setVolume/playhead/isActive issue the literals
 *     `octavius_audio_load/play/pause/seek/set_volume/playhead/is_active`
 *     with camelCase args (assetsDir/timeMs/volume01);
 *   - off-shell every leg resolves null and issues nothing.
 *   - SCOPE NOTE: output routing (which mixer/device wins, WebAudio echo
 *     prevention) needs on-device verification and is NOT claimed here. These
 *     legs are API-complete, tested, and allowlisted; the routing slice waits.
 *
 * TDD: written BEFORE the client exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-audio-transport-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeAudioTransport,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-audio-transport";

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

test("load/play/pause issue their literals", async () => {
	const calls: Call[] = [];
	const client = createNativeAudioTransport(recordingInvoke(calls));

	await client.load("/v/assets");
	await client.play();
	await client.pause();

	assert.deepEqual(
		calls.map((c) => c.command),
		["octavius_audio_load", "octavius_audio_play", "octavius_audio_pause"],
	);
	assert.deepEqual(calls[0].args, { assetsDir: "/v/assets" });
});

test("seek/setVolume send camelCase args", async () => {
	const calls: Call[] = [];
	const client = createNativeAudioTransport(recordingInvoke(calls));

	await client.seek(2500);
	await client.setVolume(0.8);

	assert.deepEqual(calls, [
		{ command: "octavius_audio_seek", args: { timeMs: 2500 } },
		{ command: "octavius_audio_set_volume", args: { volume01: 0.8 } },
	]);
});

test("playhead/isActive read back", async () => {
	const calls: Call[] = [];
	const client = createNativeAudioTransport(recordingInvoke(calls, 1234.5));

	assert.equal(await client.playhead(), 1234.5);
	assert.deepEqual(calls, [{ command: "octavius_audio_playhead", args: undefined }]);

	const calls2: Call[] = [];
	const client2 = createNativeAudioTransport(recordingInvoke(calls2, true));
	assert.equal(await client2.isActive(), true);
	assert.deepEqual(calls2, [{ command: "octavius_audio_is_active", args: undefined }]);
});

test("setFade sends camelCase ramp args", async () => {
	const calls: Call[] = [];
	const client = createNativeAudioTransport(recordingInvoke(calls));

	await client.setFade(150, 300);

	assert.deepEqual(calls, [
		{ command: "octavius_audio_set_fade", args: { fadeInMs: 150, fadeOutMs: 300 } },
	]);
});

test("off-shell every leg resolves null and issues nothing", async () => {
	const calls: Call[] = [];
	const client = createNativeAudioTransport(() => null);

	assert.equal(await client.load("/v"), null);
	assert.equal(await client.play(), null);
	assert.equal(await client.pause(), null);
	assert.equal(await client.seek(0), null);
	assert.equal(await client.setVolume(1), null);
	assert.equal(await client.setFade(0, 0), null);
	assert.equal(await client.playhead(), null);
	assert.equal(await client.isActive(), null);
	assert.equal(calls.length, 0);
});
