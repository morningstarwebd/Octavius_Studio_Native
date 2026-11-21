/**
 * Phase 1 — shared formatting and equality helpers.
 * Each named formatter pins one historical display contract so migration
 * cannot change what the user sees.
 *
 * Run with: node --import tsx --test tests/globalization-format.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import { formatBytesBinary, formatBytesSI } from "../src/lib/format/bytes";
import {
	formatAudioDuration,
	formatAudioTimecode,
	formatDurationSeconds,
	formatFrameTimecode,
	formatFrameCount,
	formatRelativeTime,
	formatSecondsFixed,
	formatSecondsSuffixed,
	formatTimeHundredths,
	formatTimeSeconds,
	formatTimeZeroPadded,
	formatTimecode,
} from "../src/lib/format/time";
import { arraysEqual, shallowEqual } from "../src/lib/equality";

test("formatTimecode: HH:MM:SS:FF with fps fallback", () => {
	assert.equal(formatTimecode(3661000, 30), "01:01:01:00");
	assert.equal(formatTimecode(1000, 0), "00:00:01:00");
});

test("formatAudioTimecode and formatFrameTimecode keep their distinct contracts", () => {
	assert.equal(formatAudioTimecode(1000, 25), "00:00:01:00");
	assert.equal(formatFrameTimecode(25, 25), "00:00:01:00");
});

test("hundredths formatters: padded vs unpadded minutes", () => {
	assert.equal(formatTimeHundredths(61500), "1:01.50");
	assert.equal(formatTimeZeroPadded(61500), "01:01.50");
});

test("second-level formatters: rounded, nullable, fixed, suffixed", () => {
	assert.equal(formatTimeSeconds(61500), "1:02");
	assert.equal(formatDurationSeconds(61500), "1:02");
	assert.equal(formatDurationSeconds(0), null);
	assert.equal(formatSecondsFixed(1500), "1.500");
	assert.equal(formatSecondsSuffixed(1500), "1.500s");
	assert.equal(formatAudioDuration(61500), "1:01.500");
});

test("formatFrameCount and formatRelativeTime", () => {
	assert.equal(formatFrameCount(3, 10), "Frame 3 / 10");
	assert.equal(formatRelativeTime(Date.now()), "Just now");
	assert.equal(formatRelativeTime(Date.now() - 3_600_000), "1h ago");
});

test("byte formatters: SI vs binary are intentionally different", () => {
	assert.equal(formatBytesSI(1000), "1 kB");
	assert.equal(formatBytesBinary(1024), "1.0KB");
	assert.equal(formatBytesSI(Number.NaN), "0 B");
});

test("equality helpers: shallow objects and nested arrays", () => {
	assert.equal(shallowEqual({ a: 1 }, { a: 1 }), true);
	assert.equal(shallowEqual(null, null), true);
	assert.equal(shallowEqual({ a: 1 }, { a: 2 }), false);
	assert.equal(arraysEqual([1, [2, 3]], [1, [2, 3]]), true);
	assert.equal(arraysEqual([1, [2]], [1, [3]]), false);
});
