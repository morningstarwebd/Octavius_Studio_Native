/**
 * tests/native-waveform-contract.test.ts
 *
 * Native waveform-bytes contract: the timeline waveform reads a native-stored
 * audio file over IPC instead of fetching the asset-protocol `src` (which the
 * asset protocol can refuse with 403, leaving a valid WAV with no waveform).
 *
 * THE CONTRACT:
 *   - `readAudioBytes` issues the literal `octavius_audio_waveform_bytes`
 *     with the camelCase arg (`nativePath` for Rust `native_path`);
 *   - off-shell it resolves null and issues nothing;
 *   - AudioWaveform prefers `details.nativePath` in the shell and keeps the
 *     `src` fetch as the fallback (an empty waveform must mean missing audio,
 *     never a 403);
 *   - the surface is allowlisted with this file as its proof.
 *
 * RUN: node --import tsx --test tests/native-waveform-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

import {
	createNativeWaveformClient,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-waveform-client";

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

const HERE = dirname(fileURLToPath(import.meta.url));
const read = (rel: string): string =>
	readFileSync(join(HERE, "..", rel), "utf8");

test("readAudioBytes issues its literal with a camelCase arg", async () => {
	const calls: Call[] = [];
	const client = createNativeWaveformClient(
		recordingInvoke(calls, { base64: "AAA=", mimeType: "audio/wav", sizeBytes: 3 }),
	);

	const view = await client.readAudioBytes("C:\\proj\\assets\\take.wav");

	assert.deepEqual(calls, [
		{
			command: "octavius_audio_waveform_bytes",
			args: { nativePath: "C:\\proj\\assets\\take.wav" },
		},
	]);
	assert.deepEqual(view, {
		base64: "AAA=",
		mimeType: "audio/wav",
		sizeBytes: 3,
	});
});

test("off-shell the leg resolves null and issues nothing", async () => {
	const calls: Call[] = [];
	const client = createNativeWaveformClient(() => null);

	assert.equal(await client.readAudioBytes("C:\\proj\\assets\\take.wav"), null);
	assert.equal(calls.length, 0);
});

test("AudioWaveform prefers nativePath and keeps the src fallback", () => {
	const src = read("src/features/editor/timeline/items/audio-waveform.tsx");

	assert.ok(
		src.includes("octavius_audio_waveform_bytes") ||
			src.includes("native-waveform-client"),
		"AudioWaveform must route through the native waveform client",
	);
	assert.ok(
		src.includes("nativePath"),
		"AudioWaveform must read details.nativePath, not only details.src",
	);
	assert.ok(
		src.includes("loadAudioData(src)"),
		"the src fetch must stay as the fallback when there is no native path",
	);
});

test("the surface is allowlisted with this file as its proof", () => {
	const allowlistPath = join(HERE, "..", "..", "..", "verify", "bridge-wiring-allowlist.json");
	assert.ok(existsSync(allowlistPath), "allowlist must exist");
	const allowlist = JSON.parse(readFileSync(allowlistPath, "utf8")) as {
		wired: Record<string, { contractTest?: string }>;
	};
	const entry = allowlist.wired["octavius_audio_waveform_bytes"];
	assert.ok(entry, "octavius_audio_waveform_bytes must be allowlisted");
	assert.ok(
		entry.contractTest?.endsWith("native-waveform-contract.test.ts"),
		"the allowlist entry must name this contract test",
	);
});
