/**
 * recording-preferences.test.ts
 *
 * The remembered capture choices are app state, not project data: a corrupt
 * entry must never block recording, and a stored choice must survive a
 * reopen. Storage is injected, so these run without a browser.
 *
 * Run with: node --import tsx --test tests/recording-preferences.test.ts
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	COUNTDOWN_CHOICES,
	DEFAULT_RECORDING_PREFERENCES,
	NO_MIC,
	parseRecordingPreferences,
	readRecordingPreferences,
	writeRecordingPreferences,
} from "../src/features/editor/recordly/model/recording-preferences";

function memoryStorage(initial: Record<string, string> = {}) {
	const data = new Map(Object.entries(initial));
	return {
		data,
		getItem: (key: string) => data.get(key) ?? null,
		setItem: (key: string, value: string) => {
			data.set(key, value);
		},
	};
}

describe("recording preferences", () => {
	it("starts from defaults when nothing is stored", () => {
		assert.deepEqual(readRecordingPreferences(null), DEFAULT_RECORDING_PREFERENCES);
		assert.deepEqual(
			readRecordingPreferences(memoryStorage()),
			DEFAULT_RECORDING_PREFERENCES,
		);
	});

	it("repairs a drifted or hostile entry instead of rejecting it", () => {
		assert.deepEqual(
			parseRecordingPreferences({
				fps: 120,
				microphone: "",
				systemAudio: "yes",
				countdown: 7,
			}),
			{ ...DEFAULT_RECORDING_PREFERENCES, fps: "30", countdown: 0 },
		);
		assert.deepEqual(parseRecordingPreferences("fast"), {
			...DEFAULT_RECORDING_PREFERENCES,
		});
	});

	it("round-trips every stored choice", () => {
		const storage = memoryStorage();
		const preferences = {
			fps: "60",
			microphone: "Microphone (USB Audio)",
			systemAudio: true,
			countdown: 5,
			autoApplyZooms: false,
			motionPreset: "bold",
			aspectRatio: "9:16",
		} as const;
		writeRecordingPreferences(preferences, storage);
		assert.deepEqual(readRecordingPreferences(storage), preferences);
	});

	it("keeps auto-zoom on for an entry stored before the choice existed", () => {
		const storage = memoryStorage();
		storage.data.set(
			"octavius-recording-preferences",
			JSON.stringify({ fps: "60", countdown: 3 }),
		);
		const preferences = readRecordingPreferences(storage);
		assert.equal(preferences.autoApplyZooms, true);
		assert.equal(preferences.fps, "60");
		assert.equal(preferences.countdown, 3);
	});

	it("survives corrupt JSON and a storage that throws", () => {
		assert.deepEqual(
			readRecordingPreferences(memoryStorage({ "x": "y" })),
			DEFAULT_RECORDING_PREFERENCES,
		);
		const corrupt = memoryStorage();
		corrupt.data.set("octavius-recording-preferences", "{not json");
		assert.deepEqual(readRecordingPreferences(corrupt), DEFAULT_RECORDING_PREFERENCES);

		const throwing = {
			getItem: () => {
				throw new Error("blocked");
			},
			setItem: () => {
				throw new Error("blocked");
			},
		};
		assert.deepEqual(readRecordingPreferences(throwing), DEFAULT_RECORDING_PREFERENCES);
		assert.doesNotThrow(() =>
			writeRecordingPreferences(DEFAULT_RECORDING_PREFERENCES, throwing),
		);
	});

	it("offers exactly the countdown choices the dialog renders", () => {
		assert.deepEqual(COUNTDOWN_CHOICES, [0, 3, 5, 10]);
		assert.equal(NO_MIC, "none");
	});
});
