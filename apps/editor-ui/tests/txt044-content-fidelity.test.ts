/**
 * TXT-044 — caption content fidelity (red-first).
 * Fallback derivation tokenizes the FULL text; retokenize keeps
 * timings for identity-matched tokens on insert, falls back to
 * by-position inheritance on replace (existing caption-text.test.ts
 * semantics preserved), and records multi-space intent as
 * spacesBefore without changing single-space output shape.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	deriveEffectiveWords,
	retokenizeCaptionText,
} from "../src/features/editor/panels/utils/caption-text";

test("fallback: words=[] derives ALL tokens from text", () => {
	const r = deriveEffectiveWords("HELLO WORLD", []);
	assert.deepEqual(r.words.map((w) => w.word), ["HELLO", "WORLD"]);
	assert.deepEqual(r.lineBreaks, []);
});

test("fallback: authored newline survives derivation", () => {
	const r = deriveEffectiveWords("AAA BBB\nCCC DDD", []);
	assert.deepEqual(r.words.map((w) => w.word), ["AAA", "BBB", "CCC", "DDD"]);
	assert.deepEqual(r.lineBreaks, [2]);
});

test("fallback: existing words win over text derivation", () => {
	const existing = [{ word: "KEEP", start: 5, end: 9 }];
	const r = deriveEffectiveWords("HELLO WORLD", existing as any);
	assert.deepEqual(r.words.map((w) => w.word), ["KEEP"]);
});

test("identity timing: inserted words do not steal matched neighbours' timing", () => {
	const prev = [
		{ word: "hello", start: 100, end: 200 },
		{ word: "world", start: 200, end: 300 },
	];
	const r = retokenizeCaptionText("hello brave world", prev as any);
	assert.deepEqual(r.words.map((w) => w.word), ["hello", "brave", "world"]);
	assert.deepEqual([r.words[0]?.start, r.words[0]?.end], [100, 200]);
	assert.deepEqual([r.words[2]?.start, r.words[2]?.end], [200, 300]);
	const brave = r.words[1]!;
	assert.ok(Number.isFinite(brave.start) && Number.isFinite(brave.end) && brave.end > brave.start);
});

test("replace keeps by-position timing (existing semantics preserved)", () => {
	const prev = [
		{ word: "hello", start: 100, end: 200 },
		{ word: "world", start: 200, end: 300 },
	];
	const r = retokenizeCaptionText("hello earth", prev as any);
	assert.deepEqual([r.words[1]?.start, r.words[1]?.end], [200, 300]);
});

test("spacesBefore recorded only for multi-space or leading spaces", () => {
	const single = retokenizeCaptionText("a b", []);
	assert.equal("spacesBefore" in (single.words[1] as any), false);
	const multi = retokenizeCaptionText("a  b   c", []);
	assert.equal((multi.words[1] as any).spacesBefore, 2);
	assert.equal((multi.words[2] as any).spacesBefore, 3);
	const leading = retokenizeCaptionText("  a b", []);
	assert.equal((leading.words[0] as any).spacesBefore, 2);
});
