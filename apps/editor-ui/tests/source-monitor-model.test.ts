/**
 * Behavioral tests for the pure Source Monitor model.
 * Run: node --import tsx --test tests/source-monitor-model.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	clampMs,
	effectiveRange,
	formatSourceTimecode,
	frameNumberAt,
	nextShuttleRate,
	rangeDurationMs,
	resolvePatching,
	snapMsToFrame,
	totalFrames,
	UNKNOWN_TIMECODE,
	type PatchTrack,
} from "../src/features/editor/panels/source-monitor/source-monitor-model";

test("timecode formats at the asset frame rate", () => {
	assert.equal(formatSourceTimecode(0, 25), "00:00:00:00");
	assert.equal(formatSourceTimecode(61000, 25), "00:01:01:00");
	assert.equal(formatSourceTimecode(1040, 25), "00:00:01:01"); // 1s + 1 frame
	assert.equal(formatSourceTimecode(3600000 + 1000, 30), "01:00:01:00");
});

test("unknown/invalid times render the placeholder, never NaN", () => {
	assert.equal(formatSourceTimecode(null, 25), UNKNOWN_TIMECODE);
	assert.equal(formatSourceTimecode(undefined, 25), UNKNOWN_TIMECODE);
	assert.equal(formatSourceTimecode(-5, 25), UNKNOWN_TIMECODE);
	assert.equal(formatSourceTimecode(Number.NaN, 25), UNKNOWN_TIMECODE);
});

test("frame numbers and totals derive from ms and fps", () => {
	assert.equal(frameNumberAt(1040, 25), 26);
	assert.equal(totalFrames(2000, 25), 50);
	assert.equal(totalFrames(0, 25), 0);
	assert.equal(totalFrames(-1, 25), 0);
});

test("snapping lands on frame boundaries", () => {
	assert.equal(snapMsToFrame(1040, 25), 1040);
	assert.equal(snapMsToFrame(1050, 25), 1040); // 26.25 frames -> 26
	assert.equal(snapMsToFrame(1065, 25), 1080); // 26.625 frames -> 27
});

test("clamp keeps times inside the asset", () => {
	assert.equal(clampMs(-10, 1000), 0);
	assert.equal(clampMs(5000, 1000), 1000);
	assert.equal(clampMs(500, 1000), 500);
});

test("shuttle ladder steps up within a direction and resets across", () => {
	assert.equal(nextShuttleRate(0, 1), 1);
	assert.equal(nextShuttleRate(1, 1), 2);
	assert.equal(nextShuttleRate(2, 1), 4);
	assert.equal(nextShuttleRate(4, 1), 4);
	assert.equal(nextShuttleRate(2, -1), -1);
	assert.equal(nextShuttleRate(-1, -1), -2);
	assert.equal(nextShuttleRate(-2, -1), -4);
	assert.equal(nextShuttleRate(-4, -1), -4);
});

test("effective range falls back to the full asset when marks are absent/invalid", () => {
	assert.deepEqual(effectiveRange(undefined, undefined, 1000), { fromMs: 0, toMs: 1000 });
	assert.deepEqual(effectiveRange(200, 800, 1000), { fromMs: 200, toMs: 800 });
	assert.deepEqual(effectiveRange(800, 200, 1000), { fromMs: 0, toMs: 1000 });
	assert.deepEqual(effectiveRange(200, undefined, 1000), { fromMs: 0, toMs: 1000 });
	assert.equal(rangeDurationMs({ fromMs: 200, toMs: 800 }), 600);
});

// ─── Phase 3 patching resolution ─────────────────────────────────────────────

const tracks: Record<string, PatchTrack> = {
	v1: { id: "v1", type: "video", order: 0, name: "V1", pairedTrackId: "a1" },
	v2: { id: "v2", type: "video", order: 1, name: "V2", locked: true },
	a1: { id: "a1", type: "audio", order: 2, name: "A1", pairedTrackId: "v1" },
	a2: { id: "a2", type: "audio", order: 3, name: "A2" },
	a3: { id: "a3", type: "audio", order: 4, name: "A3", locked: true },
};
const trackIds = ["v1", "v2", "a1", "a2", "a3"];
const streams = [
	{ index: 0, kind: "video", codec: "h264", default: true },
	{ index: 1, kind: "audio", codec: "aac", default: true },
	{ index: 2, kind: "audio", codec: "pcm" },
	{ index: 3, kind: "audio", codec: "pcm" },
] as any[];

test("patching defaults: first streams to first unlocked paired lanes", () => {
	const r = resolvePatching(tracks, trackIds, streams, { audioDestTrackIds: {} });
	assert.ok(r.ok);
	if (r.ok) {
		assert.deepEqual(r.resolved.video, { streamIndex: 0, trackId: "v1" });
		assert.deepEqual(r.resolved.audio, [{ streamIndex: 1, trackId: "a1" }]);
	}
});

test("patching validates each stream independently (V + 2 of 3 audio)", () => {
	const r = resolvePatching(tracks, trackIds, streams, {
		audioStreamIndices: [2, 3],
		audioDestTrackIds: { 2: "a2", 3: "a1" },
	});
	assert.ok(r.ok);
	if (r.ok) {
		assert.deepEqual(r.resolved.audio, [
			{ streamIndex: 2, trackId: "a2" },
			{ streamIndex: 3, trackId: "a1" },
		]);
	}
});

test("patching rejects locked destination atomically", () => {
	const r = resolvePatching(tracks, trackIds, streams, {
		videoDestTrackId: "v2",
		audioDestTrackIds: {},
	});
	assert.ok(!r.ok);
	if (!r.ok) assert.match(r.error, /^TrackLocked:/);
});

test("patching rejects duplicate destination and lane mismatch", () => {
	const dup = resolvePatching(tracks, trackIds, streams, {
		audioStreamIndices: [1, 2],
		audioDestTrackIds: { 1: "a1", 2: "a1" },
	});
	assert.ok(!dup.ok);
	if (!dup.ok) assert.match(dup.error, /^DuplicateDestination:/);
	const mismatch = resolvePatching(tracks, trackIds, streams, {
		videoDestTrackId: "a1",
		audioDestTrackIds: {},
	});
	assert.ok(!mismatch.ok);
	if (!mismatch.ok) assert.match(mismatch.error, /^LaneTypeMismatch:/);
});

test("patching video off (-1) places audio only", () => {
	const r = resolvePatching(tracks, trackIds, streams, {
		videoStreamIndex: -1,
		audioDestTrackIds: {},
	});
	assert.ok(r.ok);
	if (r.ok) {
		assert.equal(r.resolved.video, undefined);
		assert.equal(r.resolved.audio.length, 1);
	}
});
