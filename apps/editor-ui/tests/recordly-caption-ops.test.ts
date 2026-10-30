/**
 * Caption cue editing operations (split / merge / delete / retime / create).
 *
 * These are the numbers behind the panel buttons in
 * `recordly/ui/caption-section.tsx`, so they are pinned here rather than in a
 * DOM test: the panel dispatches the result of exactly these functions straight
 * into `setCaptionCuesCommand`.
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	addCue,
	createCaptionCue,
	deleteCue,
	mergeCues,
	retimeCue,
	sortCaptionCues,
	splitCue,
} from "../src/features/editor/recordly/caption-ops";
import type { CaptionCue } from "../src/features/editor/recordly/types";

/** Four evenly-spaced words over 0..4000 ms. */
const FOUR_WORDS: CaptionCue = {
	id: "a",
	startMs: 0,
	endMs: 4000,
	text: "one two three four",
	words: [
		{ text: "one", startMs: 0, endMs: 1000 },
		{ text: "two", startMs: 1000, endMs: 2000, leadingSpace: true },
		{ text: "three", startMs: 2000, endMs: 3000, leadingSpace: true },
		{ text: "four", startMs: 3000, endMs: 4000, leadingSpace: true },
	],
};

const SECOND: CaptionCue = {
	id: "b",
	startMs: 5000,
	endMs: 7000,
	text: "hello world",
	words: [
		{ text: "hello", startMs: 5000, endMs: 6000 },
		{ text: "world", startMs: 6000, endMs: 7000, leadingSpace: true },
	],
};

const THIRD: CaptionCue = {
	id: "c",
	startMs: 9000,
	endMs: 10000,
	text: "later",
	words: [{ text: "later", startMs: 9000, endMs: 10000 }],
};

function cues(): CaptionCue[] {
	return [FOUR_WORDS, SECOND, THIRD];
}

describe("createCaptionCue", () => {
	it("rounds to whole milliseconds and never builds an empty span", () => {
		const cue = createCaptionCue({ startMs: 100.6, endMs: 100.2, text: " hi " });
		assert.equal(cue.startMs, 101);
		assert.equal(cue.endMs, 102);
		assert.equal(cue.text, " hi ");
		assert.ok(cue.id.startsWith("caption-"));
	});
});

describe("splitCue", () => {
	it("splits at the nearest inter-word boundary and keeps the full span", () => {
		const next = splitCue([FOUR_WORDS], FOUR_WORDS.id, 1900);
		assert.equal(next.length, 2);
		const [left, right] = next;
		assert.equal(left.id, FOUR_WORDS.id);
		assert.deepEqual(
			left.words?.map((word) => word.text),
			["one", "two"],
		);
		assert.equal(left.startMs, 0);
		assert.equal(left.endMs, 2000);
		assert.equal(right.startMs, 2000);
		assert.equal(right.endMs, 4000);
		assert.deepEqual(
			right.words?.map((word) => word.text),
			["three", "four"],
		);
		// The two halves still read as the original sentence.
		assert.equal(`${left.text} ${right.text}`, FOUR_WORDS.text);
	});

	it("leaves a single-word cue untouched", () => {
		const source = [THIRD];
		assert.equal(splitCue(source, THIRD.id, 9500), source);
	});

	it("ignores an unknown id instead of dropping cues", () => {
		const source = [FOUR_WORDS];
		assert.equal(splitCue(source, "nope", 2000), source);
	});

	it("does not mutate the input", () => {
		const source = cues();
		const snapshot = structuredClone(source);
		splitCue(source, FOUR_WORDS.id, 2500);
		assert.deepEqual(source, snapshot);
	});
});

describe("mergeCues", () => {
	it("merges adjacent cues into the left id spanning both", () => {
		const next = mergeCues([FOUR_WORDS, SECOND], FOUR_WORDS.id, SECOND.id);
		assert.equal(next.length, 1);
		const merged = next[0];
		assert.equal(merged.id, FOUR_WORDS.id);
		assert.equal(merged.startMs, 0);
		assert.equal(merged.endMs, 7000);
		assert.equal(merged.words?.length, 6);
		assert.equal(merged.text, "one two three four hello world");
	});

	it("refuses non-adjacent cues and unknown ids", () => {
		const source = cues();
		assert.equal(mergeCues(source, FOUR_WORDS.id, THIRD.id), source);
		assert.equal(mergeCues(source, "nope", SECOND.id), source);
	});

	it("re-derives text from the merged words with single spaces", () => {
		const next = mergeCues([SECOND, THIRD], SECOND.id, THIRD.id);
		assert.equal(next.length, 1);
		assert.equal(next[0].text, "hello world later");
		assert.equal(next[0].endMs, 10000);
	});
});

describe("deleteCue", () => {
	it("removes one cue and keeps the rest sorted", () => {
		const next = deleteCue([THIRD, FOUR_WORDS, SECOND], FOUR_WORDS.id);
		assert.deepEqual(
			next.map((cue) => cue.id),
			["b", "c"],
		);
	});

	it("returns the same array when nothing matched", () => {
		const source = cues();
		assert.equal(deleteCue(source, "nope"), source);
	});
});

describe("retimeCue", () => {
	it("shifts word timings with the span and rebuilds the text", () => {
		const next = retimeCue([FOUR_WORDS], FOUR_WORDS.id, {
			startMs: 1000,
			endMs: 5000,
		});
		const cue = next[0];
		assert.equal(cue.startMs, 1000);
		assert.equal(cue.endMs, 5000);
		assert.deepEqual(
			cue.words?.map((word) => [word.startMs, word.endMs]),
			[
				[1000, 2000],
				[2000, 3000],
				[3000, 4000],
				[4000, 5000],
			],
		);
		assert.equal(cue.text, "one two three four");
	});

	it("keeps at least one millisecond per word when shrinking", () => {
		const next = retimeCue([FOUR_WORDS], FOUR_WORDS.id, {
			startMs: 1000,
			endMs: 1002,
		});
		const cue = next[0];
		// Four words need four monotonic >=1ms ranges, so the span cannot be shorter
		// than the word count.
		assert.equal(cue.endMs, 1004);
		const words = cue.words ?? [];
		assert.equal(words.length, 4);
		for (let index = 1; index < words.length; index += 1) {
			assert.ok(words[index].startMs >= words[index - 1].endMs);
			assert.ok(words[index].endMs > words[index].startMs);
		}
	});

	it("clamps a negative start to zero and ignores an unknown id", () => {
		const moved = retimeCue([FOUR_WORDS], FOUR_WORDS.id, {
			startMs: -500,
			endMs: 3000,
		});
		assert.equal(moved[0].startMs, 0);
		const source = [FOUR_WORDS];
		assert.equal(retimeCue(source, "nope", { startMs: 0, endMs: 100 }), source);
	});

	it("is a no-op when the span already matches", () => {
		const source = [FOUR_WORDS];
		assert.equal(
			retimeCue(source, FOUR_WORDS.id, {
				startMs: FOUR_WORDS.startMs,
				endMs: FOUR_WORDS.endMs,
			}),
			source,
		);
	});
});

describe("sortCaptionCues", () => {
	it("orders by start then end without mutating the input", () => {
		const source = [SECOND, FOUR_WORDS, THIRD];
		const sorted = sortCaptionCues(source);
		assert.deepEqual(
			sorted.map((cue) => cue.id),
			["a", "b", "c"],
		);
		assert.deepEqual(
			source.map((cue) => cue.id),
			["b", "a", "c"],
		);
	});

	it("adds a cue in time order", () => {
		const fresh = createCaptionCue({ startMs: 4500, endMs: 4800, text: "mid" });
		const next = addCue([FOUR_WORDS, THIRD], fresh);
		assert.deepEqual(
			next.map((cue) => cue.id),
			[FOUR_WORDS.id, fresh.id, THIRD.id],
		);
	});
});
