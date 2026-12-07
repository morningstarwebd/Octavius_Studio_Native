import assert from "node:assert/strict";
import { test } from "node:test";
import { buildProjectFromLegacyPayload } from "../src/features/editor/engine/legacy-state-adapter";
import { createEmptyProject, createTrack, engineStore } from "../src/features/editor/engine/engine-core";
import type { Clip, Project } from "../src/features/editor/engine/engine-core";

/**
 * U3: the legacy adapter replaces tracks/clips wholesale. Anything kept from
 * the previous project (keyframes, transitions, selection) must not dangle on
 * removed clips.
 */

function clip(id: string, trackId: string): Clip {
	return {
		id,
		type: "video",
		trackId,
		name: id,
		display: { from: 0, to: 1000 },
		trim: { from: 0, to: 1000 },
		transform: {
			x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
			flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
		},
		details: {},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	};
}

test("a legacy replace prunes keyframes, transitions and selection of removed clips", () => {
	const original = engineStore.getState();
	try {
		const p: Project = createEmptyProject();
		const track = createTrack("video");
		p.tracks[track.id] = track;
		p.sequences[p.rootSequenceId].trackIds.push(track.id);
		p.clips = { keep: clip("keep", track.id), gone: clip("gone", track.id) };
		p.keyframesByClip = {
			keep: { opacity: { property: "opacity", keyframes: [], defaultValue: 1 } },
			gone: { opacity: { property: "opacity", keyframes: [], defaultValue: 1 } },
		} as unknown as Project["keyframesByClip"];
		p.transitions = {
			t1: { id: "t1", outgoingClipId: "gone", incomingClipId: "keep" },
			t2: { id: "t2", outgoingClipId: "keep", incomingClipId: null },
		} as unknown as Project["transitions"];
		p.ui.selection = ["gone", "keep"];
		engineStore.dispatch({ type: "LOAD_PROJECT", payload: { project: p } });

		const next = buildProjectFromLegacyPayload({
			tracks: [{ id: track.id, type: "video", clipIds: ["keep"] }],
			trackItemsMap: {
				keep: {
					id: "keep", trackId: track.id, type: "video",
					display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 },
				},
			},
			trackItemIds: ["keep"],
			activeIds: ["gone", "keep"],
		});

		assert.ok(next.clips.keep, "the represented clip survives");
		assert.equal(next.clips.gone, undefined, "the unrepresented clip is removed");
		assert.ok(next.keyframesByClip.keep, "keyframes of a surviving clip are kept");
		assert.equal(next.keyframesByClip.gone, undefined, "keyframes of a removed clip are pruned");
		assert.equal(next.transitions.t1, undefined, "a transition touching a removed clip is pruned");
		assert.ok(next.transitions.t2, "unrelated transitions are kept");
		assert.deepEqual(next.ui.selection, ["keep"], "selection never references removed clips");
	} finally {
		engineStore.dispatch({ type: "LOAD_PROJECT", payload: { project: original } });
	}
});
