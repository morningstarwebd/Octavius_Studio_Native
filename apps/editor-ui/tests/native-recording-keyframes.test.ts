/**
 * Native keyframe ingest contract: a finished take's generated transform
 * tracks must reach the editor's keyframe system, and the clip must stop
 * applying its own region-based camera on top.
 *
 * Run with: node --import tsx --test tests/native-recording-keyframes.test.ts
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { NativeRecordingResult } from "../src/features/editor/bridge/native-recording-client";
import type { EditorCommand } from "../src/features/editor/engine/engine-core";
import {
	ingestRecording,
	type RecordingIngestDeps,
} from "../src/features/editor/recordly/adapters/recording-ingest";
import { toKeyframeTracks } from "../src/features/editor/recordly/adapters/recording-keyframes";

const RESULT: NativeRecordingResult = {
	sessionId: "session-keyframes",
	outputPath: "C:\\Temp\\octavius-recordings\\session-keyframes\\Screen Recording.mp4",
	durationMs: 4200,
	width: 1280,
	height: 720,
	fps: 60,
	sourceKind: "display",
	sourceId: "display:0",
	cursor: [{ timeMs: 500, cx: 0.4, cy: 0.6, interaction: "click" }],
	pauseIntervals: [],
	audio: false,
	keyframes: {
		tracks: [
			{
				property: "scaleX",
				defaultValue: 100,
				keyframes: [
					{
						id: "motion-scaleX-0",
						timeMs: 0,
						value: 100,
						interpolation: "preset",
						presetId: "quadOut",
						source: "tracking",
					},
					{
						id: "motion-scaleX-1",
						timeMs: 400,
						value: 180,
						interpolation: "linear",
						source: "tracking",
					},
				],
			},
		],
	},
	aspectRatio: "9:16",
	warnings: [],
};

function deps(dispatched: EditorCommand[]): RecordingIngestDeps {
	return {
		importMedia: () =>
			Promise.resolve({
				id: "asset-keyframes",
				name: "Screen Recording.mp4",
				source_name: "Screen Recording.mp4",
				kind: "video",
				duration_ms: 4200,
				width: 1280,
				height: 720,
				fps: 60,
				path: "C:\\Project\\assets\\kf.mp4",
				size_bytes: 2048,
				mime: "video/mp4",
			}),
		placeClip: () => Promise.resolve({ success: true, error: null, clipId: "clip-kf" }),
		dispatch: (command) => {
			dispatched.push(command);
			return Promise.resolve(true);
		},
		discard: () => Promise.resolve(true),
	};
}

describe("native keyframe ingest", () => {
	it("applies native tracks instead of TS regions and sets the canvas format", async () => {
		const dispatched: EditorCommand[] = [];
		const outcome = await ingestRecording(RESULT, deps(dispatched));
		assert.equal(outcome.ok, true);
		assert.deepEqual(
			dispatched.map((command) => command.type),
			["ADD_MEDIA_ASSET", "UPDATE_CLIP", "SET_CANVAS", "SET_KEYFRAME_TRACKS"],
		);
		const details = (
			dispatched[1] as { payload?: { details?: Record<string, unknown> } }
		).payload?.details;
		const recordly = details?.recordly as {
			camera: { keyframesDriven: boolean; regions: unknown[] };
			appearance: { aspectRatio: string };
		};
		assert.equal(recordly.camera.keyframesDriven, true);
		assert.deepEqual(recordly.camera.regions, []);
		assert.equal(recordly.appearance.aspectRatio, "9:16");

		const tracks = (
			dispatched[3] as { payload?: { tracks?: Record<string, unknown> } }
		).payload?.tracks;
		const scaleX = tracks?.scaleX as {
			keyframes: Array<{ time: number; value: number; presetRef?: { id: string }; source: string }>;
		};
		assert.equal(scaleX.keyframes.length, 2);
		assert.equal(scaleX.keyframes[1].time, 400);
		assert.equal(scaleX.keyframes[1].value, 180);
		assert.deepEqual(scaleX.keyframes[0].presetRef, { id: "quadOut" });
		assert.equal(scaleX.keyframes[0].source, "tracking");
	});

	it("translates every wire field into the editor's keyframe shape", () => {
		const tracks = toKeyframeTracks(RESULT.keyframes);
		assert.deepEqual(Object.keys(tracks), ["scaleX"]);
		assert.equal(tracks.scaleX.defaultValue, 100);
		assert.equal(tracks.scaleX.keyframes[0].time, 0);
	});
});
