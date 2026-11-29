/**
 * Caption timeline invariants: layer boundaries, timeline origin, and a hard
 * no-overlap guarantee for both captions and words.
 *
 * RUN: node --import tsx --test tests/caption-timeline-build.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	buildCaptionClips,
	resolveNonOverlappingRanges,
	splitLayerIntoLines,
	type CaptionLayerInput,
} from "../src/features/editor/captions/caption-timeline";

const layer = (words: Array<[string, number, number]>): CaptionLayerInput => ({
	startMs: words[0]?.[1] ?? 0,
	endMs: words[words.length - 1]?.[2] ?? 0,
	words: words.map(([text, startMs, endMs]) => ({ text, startMs, endMs })),
});

let seq = 0;
const makeId = () => `cap-${++seq}`;

function assertNoOverlap(clips: Array<{ from: number; to: number; words: Array<{ startMs: number; endMs: number }> }>) {
	const ordered = [...clips].sort((a, b) => a.from - b.from);
	for (let i = 1; i < ordered.length; i++) {
		assert.ok(ordered[i].from > ordered[i - 1].to,
			`caption ${i} (${ordered[i].from}) must start after caption ${i - 1} ends (${ordered[i - 1].to})`);
	}
	for (const clip of ordered) {
		const words = [...clip.words].sort((a, b) => a.startMs - b.startMs);
		for (let i = 1; i < words.length; i++) {
			assert.ok(words[i].startMs > words[i - 1].endMs,
				`word ${i} must not overlap the previous word`);
		}
		for (const w of words) {
			assert.ok(w.startMs >= clip.from && w.endMs <= clip.to,
				"word must stay inside its caption window");
		}
	}
}

test("engine layer boundaries are never crossed", () => {
	const clips = buildCaptionClips({
		layers: [
			layer([["Speaker", 0, 200], ["A", 200, 400]]),
			layer([["Speaker", 3000, 3200], ["B", 3200, 3400]]),
		],
		wordsPerLine: 4,
		timelineOffsetMs: 0,
		makeId,
	});
	assert.equal(clips.length, 2);
	assert.equal(clips[0].text, "Speaker A");
	assert.equal(clips[1].text, "Speaker B");
	assertNoOverlap(clips);
});

test("a silence gap inside one sentence starts a new caption", () => {
	const clips = buildCaptionClips({
		layers: [layer([["Hello", 0, 300], ["there", 300, 500], ["World", 3000, 3300]])],
		wordsPerLine: 8,
		timelineOffsetMs: 0,
		makeId,
	});
	assert.equal(clips.length, 2);
	assert.equal(clips[0].text, "Hello there");
	assert.equal(clips[1].text, "World");
	assertNoOverlap(clips);
});

test("wordsPerLine caps a caption even without punctuation or pauses", () => {
	const clips = buildCaptionClips({
		layers: [layer([["a", 0, 100], ["b", 100, 200], ["c", 200, 300], ["d", 300, 400]])],
		wordsPerLine: 2,
		timelineOffsetMs: 0,
		makeId,
	});
	assert.deepEqual(clips.map((c) => c.text), ["a b", "c d"]);
	assertNoOverlap(clips);
});

test("clip timeline offset is the origin, not zero", () => {
	const clips = buildCaptionClips({
		layers: [layer([["Hi", 0, 200]])],
		wordsPerLine: 3,
		timelineOffsetMs: 30_000,
		makeId,
	});
	assert.equal(clips[0].from, 30_000);
	assert.equal(clips[0].to, 30_200);
	assert.equal(clips[0].words[0].startMs, 30_000);
});

test("cross-layer word-time leakage cannot produce overlapping captions", () => {
	// Layer 1's last word ends at 620ms while layer 2 starts at 600ms.
	const clips = buildCaptionClips({
		layers: [
			layer([["one", 0, 300], ["two", 300, 620]]),
			layer([["three", 600, 900], ["four", 900, 1200]]),
		],
		wordsPerLine: 2,
		timelineOffsetMs: 0,
		makeId,
	});
	assertNoOverlap(clips);
});

test("equal, decreasing, and out-of-order word times are repaired", () => {
	const clips = buildCaptionClips({
		layers: [layer([["late", 500, 700], ["early", 100, 300], ["zero", 700, 700]])],
		wordsPerLine: 3,
		timelineOffsetMs: 0,
		makeId,
	});
	assertNoOverlap(clips);
	assert.ok(clips.every((c) => c.to > c.from));
});

test("resolveNonOverlappingRanges trims the earlier tail before shifting", () => {
	const out = resolveNonOverlappingRanges([
		{ from: 0, to: 1000 },
		{ from: 990, to: 2000 },
	]);
	assert.equal(out[0].to, 970);
	assert.equal(out[1].from, 990);
	assert.equal(out[1].shift, 0);
	assert.ok(out[1].from > out[0].to);
});

test("resolveNonOverlappingRanges shifts when trimming would destroy a caption", () => {
	const out = resolveNonOverlappingRanges([
		{ from: 0, to: 100 },
		{ from: 50, to: 300 },
	]);
	assert.ok(out[1].from > out[0].to);
	assert.ok(out[1].shift > 0);
});

test("a short second range cannot steal the first range's tail (regression)", () => {
	// The trim branch previously clamped to the CURRENT range's minimum and
	// produced [0,120] + [50,200] — a 70ms overlap.
	const out = resolveNonOverlappingRanges([
		{ from: 0, to: 1000 },
		{ from: 50, to: 200 },
	]);
	assert.ok(out[1].from > out[0].to, `still overlapping: ${JSON.stringify(out)}`);

	const clips = buildCaptionClips({
		layers: [
			layer([["one", 0, 1000]]),
			layer([["two", 50, 200]]),
		],
		wordsPerLine: 3,
		timelineOffsetMs: 0,
		makeId,
	});
	assertNoOverlap(clips);
});

test("splitLayerIntoLines honours both width and pause", () => {
	const words = splitLayerIntoLines(
		[
			{ word: "a", startMs: 0, endMs: 100, isPower: false },
			{ word: "b", startMs: 100, endMs: 200, isPower: false },
			{ word: "c", startMs: 900, endMs: 1000, isPower: false },
		],
		3,
	);
	assert.deepEqual(words.map((line) => line.map((w) => w.word)), [["a", "b"], ["c"]]);
});
