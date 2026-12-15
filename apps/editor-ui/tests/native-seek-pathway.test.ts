/**
 * tests/native-seek-pathway.test.ts
 *
 * PLAY-001A — one authoritative seek pathway.
 *
 * A paused user seek must do THREE things atomically from the caller's point
 * of view: move the store playhead, seek the native transport (whose paused
 * response drives the on-demand still), and seek native audio. Surfaces that
 * only dispatched `setPlayhead` moved the timeline timecode while the Program
 * Monitor kept showing the old frame. This pins the pathway's contract with
 * injected deps: every leg fires, in order, with the requested time.
 *
 * RUN: node --import tsx --test tests/native-seek-pathway.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { createSeekToTime } from "../src/features/editor/player/native-seek";

test("seek pathway dispatches the playhead and drives transport+audio seeks", () => {
	const order: string[] = [];
	const seen: Record<string, number> = {};
	const seekToTime = createSeekToTime({
		dispatchSetPlayhead: (ms) => { order.push("store"); seen.store = ms; },
		driveTransportSeek: (ms) => { order.push("transport"); seen.transport = ms; },
		driveAudioSeek: (ms) => { order.push("audio"); seen.audio = ms; },
	});

	seekToTime(1234.5);

	assert.deepEqual(order, ["store", "transport", "audio"]);
	assert.deepEqual(seen, { store: 1234.5, transport: 1234.5, audio: 1234.5 });
});

test("seek pathway forwards zero and fractional positions unchanged", () => {
	const seen: number[] = [];
	const seekToTime = createSeekToTime({
		dispatchSetPlayhead: (ms) => { seen.push(ms); },
		driveTransportSeek: () => {},
		driveAudioSeek: () => {},
	});
	seekToTime(0);
	seekToTime(33.37);
	assert.deepEqual(seen, [0, 33.37]);
});
