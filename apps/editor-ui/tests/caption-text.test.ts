/**
 * Sanity tests for the caption text-editing helper.
 *
 * The text-area in the Subtitle Edit panel lets the user edit text freely,
 * including pressing Enter for line breaks. We need a deterministic
 * tokenization that:
 *   1. Returns a clean list of words from the new text.
 *   2. Returns an array of `lineBreaks` indices where lines should break.
 *   3. Preserves the original word timestamps where possible.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	retokenizeCaptionText,
	tokenize,
} from "../src/features/editor/panels/utils/caption-text";

test("tokenize: splits on whitespace and skips empty tokens", () => {
	assert.deepEqual(tokenize("hello world"), ["hello", "world"]);
	assert.deepEqual(tokenize("  one  two\tthree\nfour  "), [
		"one",
		"two",
		"three",
		"four",
	]);
	assert.deepEqual(tokenize(""), []);
});

test("retokenizeCaptionText: single line returns zero line breaks", () => {
	const result = retokenizeCaptionText("hello world", []);
	assert.deepEqual(result.lineBreaks, []);
	assert.equal(result.words.length, 2);
	assert.equal(result.words[0]?.word, "hello");
	assert.equal(result.words[1]?.word, "world");
});

test("retokenizeCaptionText: one newline produces one line break at index 2", () => {
	const result = retokenizeCaptionText("hello world\nfoo bar", []);
	assert.deepEqual(result.lineBreaks, [2]);
	assert.equal(result.words.length, 4);
	assert.equal(result.words[0]?.word, "hello");
	assert.equal(result.words[2]?.word, "foo");
});

test("retokenizeCaptionText: multiple newlines produce multiple line breaks", () => {
	const result = retokenizeCaptionText("a b c\nd e\nf", []);
	assert.deepEqual(result.lineBreaks, [3, 5]);
	assert.equal(result.words.length, 6);
});

test("retokenizeCaptionText: empty text returns empty words and no breaks", () => {
	const result = retokenizeCaptionText("", []);
	assert.deepEqual(result.lineBreaks, []);
	assert.deepEqual(result.words, []);
});

test("retokenizeCaptionText: blank lines in the middle are collapsed (no extra break)", () => {
	// "a b\n\nc d" splits to ["a b", "", "c d"].
	// The blank middle line has no words, so it does not produce a break.
	// The renderer cannot render an empty line anyway.
	const result = retokenizeCaptionText("a b\n\nc d", []);
	assert.equal(result.words.length, 4);
	assert.deepEqual(result.lineBreaks, [2]);
});

test("retokenizeCaptionText: preserves existing word timestamps when count matches", () => {
	const originalWords = [
		{ word: "hello", start: 100, end: 200 },
		{ word: "world", start: 200, end: 300 },
		{ word: "foo", start: 300, end: 400 },
		{ word: "bar", start: 400, end: 500 },
	];
	const result = retokenizeCaptionText("hello world\nfoo bar", originalWords);
	assert.equal(result.words.length, 4);
	assert.deepEqual(result.words[0], {
		word: "hello",
		start: 100,
		end: 200,
	});
	assert.deepEqual(result.words[2], {
		word: "foo",
		start: 300,
		end: 400,
	});
	assert.deepEqual(result.lineBreaks, [2]);
});

test("retokenizeCaptionText: when text grows, new words chain neighbour timing — never NaN (CP-3)", () => {
	const originalWords = [
		{ word: "hello", start: 100, end: 200 },
		{ word: "world", start: 200, end: 300 },
	];
	const result = retokenizeCaptionText("this is a new sentence", originalWords);
	assert.equal(result.words.length, 5);
	// First two words reuse the old timestamps by position.
	assert.equal(result.words[0]?.start, 100);
	assert.equal(result.words[0]?.end, 200);
	assert.equal(result.words[1]?.start, 200);
	assert.equal(result.words[1]?.end, 300);
	// Words 3,4,5 chain after the last timed word at its 100 ms cadence.
	assert.deepEqual(
		result.words.slice(2).map((w) => [w.start, w.end]),
		[[300, 400], [400, 500], [500, 600]],
	);
	for (const w of result.words) {
		assert.ok(Number.isFinite(w.start) && Number.isFinite(w.end), `word "${w.word}" must be finite`);
	}
	assert.deepEqual(result.lineBreaks, []);
});

test("retokenizeCaptionText: legacy NaN timings are repaired, not propagated (CP-3)", () => {
	const originalWords = [
		{ word: "hello", start: 100, end: 200 },
		{ word: "world", start: Number.NaN, end: Number.NaN },
		{ word: "foo", start: 300, end: 450 },
	];
	const result = retokenizeCaptionText("hello brave new world", originalWords);
	assert.equal(result.words.length, 4);
	for (const w of result.words) {
		assert.ok(Number.isFinite(w.start) && Number.isFinite(w.end) && w.end > w.start,
			`word "${w.word}" must have a finite positive span`);
	}
	// The usable first word keeps its exact timing.
	assert.deepEqual([result.words[0]?.start, result.words[0]?.end], [100, 200]);
});

test("retokenizeCaptionText: with no previous timing, words distribute over the window (CP-3)", () => {
	const result = retokenizeCaptionText("one two three four", [], { from: 1000, to: 5000 });
	assert.deepEqual(
		result.words.map((w) => [w.start, w.end]),
		[[1000, 2000], [2000, 3000], [3000, 4000], [4000, 5000]],
	);
});

test("retokenizeCaptionText: with neither timing nor window, words still get finite spans (CP-3)", () => {
	const result = retokenizeCaptionText("one two", []);
	for (const w of result.words) {
		assert.ok(Number.isFinite(w.start) && Number.isFinite(w.end) && w.end > w.start);
	}
});

test("retokenizeCaptionText: when text shrinks, remaining words keep their timestamps", () => {
	const originalWords = [
		{ word: "hello", start: 100, end: 200 },
		{ word: "world", start: 200, end: 300 },
		{ word: "foo", start: 300, end: 400 },
		{ word: "bar", start: 400, end: 500 },
	];
	const result = retokenizeCaptionText("hello", originalWords);
	assert.equal(result.words.length, 1);
	assert.equal(result.words[0]?.start, 100);
	assert.equal(result.words[0]?.end, 200);
	assert.deepEqual(result.lineBreaks, []);
});

test("retokenizeCaptionText: trailing newline produces a trailing line break (no extra word)", () => {
	// "a b\n" splits to ["a b", ""]. The empty trailing line is skipped
	// (0 words), so we only push a break for "a b" -> wordIdx 2.
	const result = retokenizeCaptionText("a b\n", []);
	assert.deepEqual(result.lineBreaks, [2]);
	assert.equal(result.words.length, 2);
});

test("retokenizeCaptionText: preserves is_keyword / is_power flags from previous words", () => {
	const originalWords = [
		{ word: "amazing", start: 100, end: 200, is_keyword: true, is_power: true },
		{ word: "world", start: 200, end: 300 },
	];
	const result = retokenizeCaptionText("amazing world", originalWords);
	assert.deepEqual(result.words[0], {
		word: "amazing",
		start: 100,
		end: 200,
		is_keyword: true,
		is_power: true,
	});
	assert.deepEqual(result.words[1], {
		word: "world",
		start: 200,
		end: 300,
	});
});
