/**
 * SRT / WebVTT sidecars for the recording's caption cues.
 *
 * Pinned here because the panel hands exactly these strings to the browser's
 * download anchor: a wrong separator or an unsorted block would produce a
 * file a player silently refuses.
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	captionSidecar,
	cuesToSrt,
	cuesToVtt,
	formatSidecarTimestamp,
} from "../src/features/editor/recordly/caption-sidecar";
import type { CaptionCue } from "../src/features/editor/recordly/types";

const cue = (
	id: string,
	startMs: number,
	endMs: number,
	text: string,
): CaptionCue => ({
	id,
	startMs,
	endMs,
	text,
});

describe("caption sidecars", () => {
	it("formats timestamps with the separator each format requires", () => {
		assert.equal(formatSidecarTimestamp(0, ","), "00:00:00,000");
		assert.equal(formatSidecarTimestamp(0, "."), "00:00:00.000");
		assert.equal(formatSidecarTimestamp(61_005, ","), "00:01:01,005");
		assert.equal(formatSidecarTimestamp(3_723_456, ","), "01:02:03,456");
		// Non-finite and negative inputs clamp to zero rather than printing NaN.
		assert.equal(formatSidecarTimestamp(Number.NaN, ","), "00:00:00,000");
		assert.equal(formatSidecarTimestamp(-50, ","), "00:00:00,000");
	});

	it("writes numbered SRT blocks sorted by start time", () => {
		const srt = cuesToSrt([
			cue("b", 3000, 4000, "second"),
			cue("a", 1000, 2500, "first"),
		]);
		assert.equal(
			srt,
			[
				"1",
				"00:00:01,000 --> 00:00:02,500",
				"first",
				"",
				"2",
				"00:00:03,000 --> 00:00:04,000",
				"second",
				"",
			].join("\n"),
		);
	});

	it("gives a zero-length cue one millisecond instead of dropping it", () => {
		const srt = cuesToSrt([cue("a", 1500, 1500, "instant")]);
		assert.ok(srt.includes("00:00:01,500 --> 00:00:01,501"));
		assert.ok(srt.includes("instant"));
	});

	it("writes a WEBVTT header and dot timestamps without sequence numbers", () => {
		const vtt = cuesToVtt([cue("a", 1000, 2000, "hello")]);
		assert.equal(vtt, "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nhello\n");
	});

	it("keeps an empty list valid in both formats", () => {
		assert.equal(cuesToSrt([]), "");
		assert.equal(cuesToVtt([]), "WEBVTT\n");
	});

	it("names the sidecar and its mime type per format", () => {
		const srt = captionSidecar([cue("a", 0, 1000, "x")], "srt");
		assert.equal(srt.filename, "captions.srt");
		assert.equal(srt.mime, "application/x-subrip");
		const vtt = captionSidecar([cue("a", 0, 1000, "x")], "vtt");
		assert.equal(vtt.filename, "captions.vtt");
		assert.equal(vtt.mime, "text/vtt");
	});
});
