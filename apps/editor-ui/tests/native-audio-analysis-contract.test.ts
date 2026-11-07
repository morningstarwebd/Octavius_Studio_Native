/**
 * tests/native-audio-analysis-contract.test.ts
 *
 * Native audio-analysis contract (`octavius_audio_analyze`).
 *
 * THE CONTRACT:
 *   - the leg issues the literal `octavius_audio_analyze` with camelCase args
 *     (`nativePath`, optional `options`);
 *   - omitting options sends no `options` key at all (the shell then asks for
 *     the full drawer set) rather than an empty object;
 *   - off-shell the leg resolves null and issues nothing;
 *   - the report shape is the one the drawer reads: integrated LUFS, true peak
 *     and sample peak are nullable because JSON has no `-inf` (digital
 *     silence), and `finiteOrNull` normalises them for display.
 *
 * RUN: node --import tsx --test tests/native-audio-analysis-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	DRAWER_ANALYSIS_OPTIONS,
	createNativeAudioAnalysisClient,
	finiteOrNull,
	type AudioAnalysisReport,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-audio-analysis-client";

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

const REPORT: AudioAnalysisReport = {
	analysisVersion: 1,
	sampleRate: 48000,
	channelCount: 2,
	frames: 96000,
	durationSecs: 2,
	levels: { peakDb: -6.02, rmsDb: -9.03, channelPeakDb: [-6.02, -6.02], channelRmsDb: [-9.03, -9.03] },
	loudness: {
		momentaryLufs: -20.7,
		momentaryMaxLufs: -20.7,
		shortTermLufs: -20.7,
		integratedLufs: -20.7,
		loudnessRangeLu: 0,
		gatedBlocks: 17,
		totalBlocks: 17,
		shortSource: false,
	},
	truePeak: { peakDbtp: -6.01, channelDbtp: [-6.01, -6.01], interpolatedSamples: 1234 },
	waveform: [],
	spectrum: null,
	stereo: null,
	detection: null,
};

test("analyze issues its literal with camelCase args", async () => {
	const calls: Call[] = [];
	const client = createNativeAudioAnalysisClient(recordingInvoke(calls, REPORT));

	const report = await client.analyze("/p/assets/take.wav", DRAWER_ANALYSIS_OPTIONS);

	assert.deepEqual(calls.map((c) => c.command), ["octavius_audio_analyze"]);
	assert.equal(calls[0].args?.nativePath, "/p/assets/take.wav");
	assert.deepEqual(calls[0].args?.options, DRAWER_ANALYSIS_OPTIONS);
	assert.equal(report?.loudness?.integratedLufs, -20.7);
});

test("omitting options sends no options key", async () => {
	const calls: Call[] = [];
	const client = createNativeAudioAnalysisClient(recordingInvoke(calls, REPORT));

	await client.analyze("/p/assets/take.wav");
	await client.analyze("/p/assets/take.wav", null);

	assert.deepEqual(Object.keys(calls[0].args ?? {}), ["nativePath"]);
	assert.deepEqual(Object.keys(calls[1].args ?? {}), ["nativePath"]);
});

test("off-shell resolves null without retrying or fabricating a result", async () => {
	const calls: Call[] = [];
	// What `invokeNative` does off-shell: hand back null, issue nothing.
	const offline: NativeInvoke = <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return null;
	};
	const client = createNativeAudioAnalysisClient(offline);

	assert.equal(await client.analyze("/p/assets/take.wav"), null);
	assert.equal(await client.analyze("/p/assets/take.wav", DRAWER_ANALYSIS_OPTIONS), null);
	assert.equal(calls.length, 2, "one leg per call, no retry");
	assert.ok(calls.every((c) => c.command === "octavius_audio_analyze"));
});

test("rejections propagate to the caller", async () => {
	const failing: NativeInvoke = () => Promise.reject(new Error("path belongs to another project"));
	const client = createNativeAudioAnalysisClient(failing);

	await assert.rejects(
		() => client.analyze("/other/assets/take.wav"),
		/path belongs to another project/,
	);
});

test("finiteOrNull turns JSON null and non-finite values into null", () => {
	assert.equal(finiteOrNull(null), null);
	assert.equal(finiteOrNull(undefined), null);
	assert.equal(finiteOrNull(Number.NEGATIVE_INFINITY), null);
	assert.equal(finiteOrNull(Number.NaN), null);
	assert.equal(finiteOrNull(-20.7), -20.7);
	assert.equal(finiteOrNull(0), 0);
});

test("digital-silence report maps to nullable drawer values", () => {
	// What serde does with -inf: null on the wire.
	const silent: AudioAnalysisReport = {
		...REPORT,
		levels: { peakDb: null, rmsDb: null, channelPeakDb: [null, null], channelRmsDb: [null, null] },
		loudness: REPORT.loudness
			? { ...REPORT.loudness, momentaryLufs: null, shortTermLufs: null, integratedLufs: null }
			: null,
		truePeak: { peakDbtp: null, channelDbtp: [null, null], interpolatedSamples: 0 },
	};
	assert.equal(finiteOrNull(silent.loudness?.integratedLufs), null);
	assert.equal(finiteOrNull(silent.truePeak?.peakDbtp), null);
	assert.equal(finiteOrNull(silent.levels.peakDb), null);
});

test("drawer options ask only for the sections the drawer shows", () => {
	assert.equal(DRAWER_ANALYSIS_OPTIONS.loudness, true);
	assert.equal(DRAWER_ANALYSIS_OPTIONS.truePeak, true);
	assert.equal(DRAWER_ANALYSIS_OPTIONS.waveformBuckets, 0);
	assert.equal(DRAWER_ANALYSIS_OPTIONS.spectrumFftSize, 0);
	assert.equal(DRAWER_ANALYSIS_OPTIONS.detection, false);
});
