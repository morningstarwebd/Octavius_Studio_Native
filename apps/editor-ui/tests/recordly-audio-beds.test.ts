/**
 * recordly/audio-bed-plan — reconciling audio beds onto the Octavius timeline.
 *
 * Run with: node --import tsx --test tests/recordly-audio-beds.test.ts
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { Clip, EditorCommand, Track } from "../src/features/editor/engine/engine-core";
import { createTrack } from "../src/features/editor/engine/engine-core";
import {
	AUDIO_REGION_DETAILS_KEY,
	audioRegionToClip,
} from "../src/features/editor/recordly/audio-to-clip";
import {
	materialisedBedClips,
	planAudioBeds,
} from "../src/features/editor/recordly/audio-bed-plan";
import type { AudioRegion } from "../src/features/editor/recordly/types";

function region(overrides: Partial<AudioRegion> = {}): AudioRegion {
	return {
		id: "audio-1",
		startMs: 1000,
		endMs: 3000,
		audioPath: "/media/music.mp3",
		volume: 1,
		...overrides,
	};
}

function track(name = "A1", order = 0): Track {
	return createTrack("audio", { name, order });
}

function types(commands: EditorCommand[]): string[] {
	return commands.map((command) => command.type);
}

describe("planAudioBeds", () => {
	it("does nothing when there are neither regions nor placed beds", () => {
		assert.equal(
			planAudioBeds({ regions: [], clips: [], tracks: [] }),
			null,
		);
	});

	it("creates an audio lane and one clip per region on a fresh timeline", () => {
		const plan = planAudioBeds({
			regions: [region()],
			clips: [],
			tracks: [],
		});
		assert.ok(plan);
		assert.deepEqual(types(plan.commands), ["ADD_TRACK", "ADD_CLIP"]);
		const addTrack = plan.commands[0] as Extract<EditorCommand, { type: "ADD_TRACK" }>;
		assert.equal(addTrack.payload.track.type, "audio");
		assert.equal(addTrack.payload.track.name, "A1");
		const addClip = plan.commands[1] as Extract<EditorCommand, { type: "ADD_CLIP" }>;
		assert.equal(addClip.payload.trackId, plan.trackId);
		assert.equal(addClip.payload.clip.details.volume, 100);
		assert.equal(
			addClip.payload.clip.details[AUDIO_REGION_DETAILS_KEY],
			"audio-1",
		);
		assert.equal(plan.added, 1);
	});

	it("maps region volume onto the clip's 0..100 units", () => {
		const plan = planAudioBeds({
			regions: [region({ volume: 0.5 })],
			clips: [],
			tracks: [track()],
		});
		assert.ok(plan);
		const addClip = plan.commands[0] as Extract<EditorCommand, { type: "ADD_CLIP" }>;
		assert.equal(addClip.payload.clip.details.volume, 50);
	});

	it("reuses an existing audio lane instead of creating a second one", () => {
		const lane = track("A2", 3);
		const plan = planAudioBeds({
			regions: [region()],
			clips: [],
			tracks: [lane],
		});
		assert.ok(plan);
		assert.deepEqual(types(plan.commands), ["ADD_CLIP"]);
		assert.equal(plan.trackId, lane.id);
	});

	it("is idempotent once the bed is already materialised", () => {
		const lane = track();
		const placed = audioRegionToClip(region(), { trackId: lane.id });
		const plan = planAudioBeds({
			regions: [region()],
			clips: [placed],
			tracks: [lane],
		});
		assert.ok(plan);
		assert.deepEqual(plan.commands, []);
		assert.equal(plan.trackId, lane.id);
	});

	it("updates a bed whose region moved", () => {
		const lane = track();
		const placed = audioRegionToClip(region(), { trackId: lane.id });
		const plan = planAudioBeds({
			regions: [region({ startMs: 5000, endMs: 7000 })],
			clips: [placed],
			tracks: [lane],
		});
		assert.ok(plan);
		assert.deepEqual(types(plan.commands), ["UPDATE_CLIP"]);
		const update = plan.commands[0] as Extract<EditorCommand, { type: "UPDATE_CLIP" }>;
		assert.deepEqual(update.payload.display, { from: 5000, to: 7000 });
	});

	it("deletes a bed whose region is gone", () => {
		const lane = track();
		const placed = audioRegionToClip(region(), { trackId: lane.id });
		const plan = planAudioBeds({
			regions: [],
			clips: [placed],
			tracks: [lane],
		});
		assert.ok(plan);
		assert.deepEqual(types(plan.commands), ["DELETE_CLIP"]);
		const remove = plan.commands[0] as Extract<EditorCommand, { type: "DELETE_CLIP" }>;
		assert.deepEqual(remove.payload.clipIds, [placed.id]);
	});

	it("honours a pinned lane", () => {
		const a1 = track("A1", 0);
		const a2 = track("A2", 1);
		const plan = planAudioBeds({
			regions: [region()],
			clips: [],
			tracks: [a1, a2],
			trackId: a2.id,
		});
		assert.ok(plan);
		const addClip = plan.commands[0] as Extract<EditorCommand, { type: "ADD_CLIP" }>;
		assert.equal(addClip.payload.trackId, a2.id);
		assert.equal(plan.trackId, a2.id);
	});

	it("only treats clips carrying the region key as materialised beds", () => {
		const lane = track();
		const unrelated: Clip = {
			...audioRegionToClip(region({ id: "audio-9" }), { trackId: lane.id }),
			id: "plain-audio",
			details: { src: "/media/other.mp3" },
		};
		assert.deepEqual(materialisedBedClips([unrelated]), []);
	});
});
