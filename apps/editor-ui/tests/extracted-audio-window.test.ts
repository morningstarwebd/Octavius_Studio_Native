/**
 * tests/extracted-audio-window.test.ts
 *
 * Item 4A — the companion WAV is a slice of the source, so the companion
 * clip's `trim` must be expressed in the WAV's own timebase (starting at 0).
 *
 * Regression this pins down: the old companion used the SOURCE in/out
 * (`trim.from = sourceInMs`). Every consumer then seeks `trim.from` into the
 * WAV — which already starts at `sourceInMs` — so any trimmed insert played
 * audio shifted by the in-point (and drew the wrong waveform region).
 *
 * RUN: node --import tsx --test tests/extracted-audio-window.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";
import { resolveExtractedAudioWindow } from "../src/store/extracted-audio-window";

test("full-source insert is unchanged: trim spans the whole WAV", () => {
	const w = resolveExtractedAudioWindow({
		displayFromMs: 0,
		displayToMs: 663_000,
		assetDurationMs: 663_000,
	});
	assert.deepEqual(w.trim, { from: 0, to: 663_000 });
	assert.deepEqual(w.display, { from: 0, to: 663_000 });
	assert.equal(w.sourceDurationSec, 663);
	assert.equal(w.insertionIn, 0);
	assert.equal(w.insertionOut, 663_000);
});

test("trimmed insert starts the WAV at zero, not at the source in-point", () => {
	// Source monitor selected [10s, 40s); ffmpeg wrote exactly 30s of PCM.
	const w = resolveExtractedAudioWindow({
		displayFromMs: 5_000, // placed 5s into the timeline
		displayToMs: 35_000,
		assetDurationMs: 30_000,
	});
	assert.deepEqual(
		w.trim,
		{ from: 0, to: 30_000 },
		"trim must be WAV-relative; the source in-point belongs to the asset probe, not the clip",
	);
	assert.deepEqual(w.display, { from: 5_000, to: 35_000 });
	assert.equal(w.sourceDurationSec, 30);
	assert.equal(w.insertionIn, 0);
	assert.equal(w.insertionOut, 30_000);
});

test("a slightly short WAV never claims audio the file does not hold", () => {
	const w = resolveExtractedAudioWindow({
		displayFromMs: 0,
		displayToMs: 30_000,
		assetDurationMs: 29_975, // container/rounding
	});
	assert.equal(w.trim.from, 0);
	assert.equal(w.trim.to, 29_975);
	assert.equal(w.insertionOut, 29_975);
	assert.equal(w.sourceDurationSec, 29.975);
});

test("a slightly long WAV is bounded by the timeline span", () => {
	const w = resolveExtractedAudioWindow({
		displayFromMs: 1_000,
		displayToMs: 31_000,
		assetDurationMs: 30_050,
	});
	assert.deepEqual(w.trim, { from: 0, to: 30_000 });
	assert.equal(w.display.to, 31_000);
});

test("an unprobed WAV falls back to the placed span, still zero-based", () => {
	const w = resolveExtractedAudioWindow({
		displayFromMs: 2_000,
		displayToMs: 8_000,
		assetDurationMs: null,
	});
	assert.deepEqual(w.trim, { from: 0, to: 6_000 });
	assert.equal(w.sourceDurationSec, 6);
});

test("a degenerate span still yields a positive, ordered window", () => {
	const w = resolveExtractedAudioWindow({
		displayFromMs: 4_000,
		displayToMs: 4_000,
		assetDurationMs: 0,
	});
	assert.equal(w.trim.from, 0);
	assert.ok(w.trim.to >= 1);
	assert.ok(w.display.to > w.display.from);
});

test("trim.from is always zero, regardless of placement", () => {
	for (const [from, to, asset] of [
		[0, 663_000, 663_000],
		[5_000, 35_000, 30_000],
		[120_000, 150_000, 30_000],
	] as const) {
		const w = resolveExtractedAudioWindow({
			displayFromMs: from,
			displayToMs: to,
			assetDurationMs: asset,
		});
		assert.equal(w.trim.from, 0, `trim.from must be 0 for display ${from}..${to}`);
	}
});