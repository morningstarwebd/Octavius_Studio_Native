/**
 * tests/native-audio-stale-play.test.ts
 *
 * A `play` intent is deferred behind `ensureFreshBuffer` (a full project mix
 * render — unbounded latency). A `pause` landing while the buffer loads must
 * win; without the guard the late `play` continuation re-arms the sink AFTER
 * the pause committed — audio over a paused timeline.
 *
 * RUN: node --import tsx --test tests/native-audio-stale-play.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	driveNativeAudio,
	installNativeAudioDriver,
} from "../src/features/editor/player/native-audio-driver";

function installFakeAudioShell(onCommand: (command: string) => Promise<unknown>) {
	const g = globalThis as unknown as { window?: unknown };
	const previous = g.window;
	g.window = {
		__TAURI_INTERNALS__: {
			invoke: (command: string) => onCommand(command),
			transformCallback: () => 0,
			unregisterCallback: () => {},
		},
	};
	return () => {
		if (previous === undefined) delete g.window;
		else g.window = previous;
	};
}

test("a pause during the buffer load cancels the deferred play", async () => {
	const calls: string[] = [];
	let resolveLoad!: () => void;
	const loadGate = new Promise<unknown>((resolve) => {
		resolveLoad = () => resolve(null);
	});
	const restore = installFakeAudioShell((command) => {
		calls.push(command);
		if (command === "octavius_audio_session_create") return loadGate;
		return Promise.resolve(null);
	});
	const teardown = installNativeAudioDriver();
	try {
		const playPromise = driveNativeAudio({ type: "play" });
		// The pause lands while the mix render is still in flight.
		const paused = await driveNativeAudio({ type: "pause" });
		assert.equal(paused, true, "the pause itself must still reach the sink");
		resolveLoad();
		const played = await playPromise;
		assert.equal(played, false, "a stale play must not arm the sink after pause");
		assert.ok(
			!calls.includes("octavius_audio_session_play"),
			"no play command may reach Rust once the pause has won",
		);
		assert.ok(calls.includes("octavius_audio_session_pause"));
	} finally {
		teardown();
		restore();
	}
});

test("an uninterrupted play still reaches the sink after the load", async () => {
	const calls: string[] = [];
	const restore = installFakeAudioShell((command) => {
		calls.push(command);
		return Promise.resolve(null);
	});
	const teardown = installNativeAudioDriver();
	try {
		const played = await driveNativeAudio({ type: "play" });
		assert.equal(played, true);
		assert.ok(
			calls.includes("octavius_audio_session_create"),
			"first play renders the buffer",
		);
		assert.ok(calls.includes("octavius_audio_session_play"), "then arms the sink");
	} finally {
		teardown();
		restore();
	}
});
