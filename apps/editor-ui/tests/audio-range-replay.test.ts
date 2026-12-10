/**
 * tests/audio-range-replay.test.ts
 *
 * Split-minted-id replay divergence (found in integrated qualification):
 * `runAtomicOp` recorded commands during the local leg and replayed them
 * verbatim. SPLIT_CLIP mints segment ids per-store, so the follow-up
 * DELETE_CLIP carried a LOCAL id the native store never had — and Rust
 * answers `true` for unknown ids, so the delete silently did nothing
 * natively and the segment would resurrect at the next hydrate.
 *
 * This test drives two real EngineStores through the exact deleteRange
 * command shape: a verbatim-replay CONTROL (must diverge — proves the
 * defect), then the translated `replayRecordedBatch` (must converge).
 *
 * RUN: node --import tsx --test tests/audio-range-replay.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { EngineStore, createEmptyProject, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip, EditorCommand, Project } from "../src/features/editor/engine/engine-core";
import { addClip, addTrack, deleteClips, splitClip } from "../src/features/editor/engine/commands";
import {
	clipDescriptors,
	matchMinted,
	mintedSince,
	replayRecordedBatch,
	rewriteCommandIds,
	type MintedClip,
} from "../src/features/editor/engine/audio-range-replay";

function makeAudio(id: string, trackId: string): Clip {
	return {
		id,
		name: id,
		type: "audio",
		trackId,
		display: { from: 0, to: 10000 },
		trim: { from: 0, to: 10000 },
		transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
		details: {},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	} as Clip;
}

function ranges(p: Project): string[] {
	return Object.values(p.clips)
		.map((c) => `${c.trackId}:${c.display.from}-${c.display.to}`)
		.sort();
}

/** Run the deleteRange command shape on a fresh local store; return the recording. */
function recordDeleteRange() {
	const initial = createEmptyProject() as Project;
	const local = new EngineStore(initial);
	const track = createTrack("audio", { name: "A1", order: 0 });
	local.dispatch(addTrack(track));
	local.dispatch(addClip(makeAudio("a1", track.id)));

	const commands: EditorCommand[] = [];
	const mintedByIndex = new Map<number, MintedClip[]>();
	const rec = (cmd: EditorCommand) => {
		const before = clipDescriptors(local.getState().clips);
		const index = commands.length;
		commands.push(cmd);
		local.dispatch(cmd);
		if (cmd.type === "SPLIT_CLIP") {
			const minted = mintedSince(before, clipDescriptors(local.getState().clips));
			if (minted.length > 0) mintedByIndex.set(index, minted);
		}
	};

	// splitRange shape: split at 3000, then at 7000, delete the middle.
	rec(splitClip("a1", 3000));
	const mid1 = Object.values(local.getState().clips)
		.find((c) => c.display.from === 3000)!.id;
	rec(splitClip(mid1, 7000));
	const mid = Object.values(local.getState().clips)
		.find((c) => c.display.from === 3000 && c.display.to === 7000)!.id;
	rec(deleteClips([mid]));

	return { initial, track, local, commands, mintedByIndex };
}

function freshNativeMirror(initial: Project, trackId: string) {
	const mirror = new EngineStore(structuredClone(initial) as Project);
	mirror.dispatch(addTrack({ ...(createTrack("audio", { name: "A1", order: 0 })), id: trackId } as never));
	mirror.dispatch(addClip(makeAudio("a1", trackId)));
	return mirror;
}

test("control: verbatim replay diverges (local segment ids mean nothing natively)", () => {
	const { initial, track, local, commands } = recordDeleteRange();
	const mirror = freshNativeMirror(initial, track.id);
	for (const cmd of commands) {
		mirror.dispatch(structuredClone(cmd));
	}
	assert.notDeepEqual(
		ranges(mirror.getState()),
		ranges(local.getState()),
		"verbatim replay must reproduce the silent divergence",
	);
});

test("translated replay converges: the mid segment is deleted on both legs", async () => {
	const { initial, track, local, commands, mintedByIndex } = recordDeleteRange();
	const mirror = freshNativeMirror(initial, track.id);

	await replayRecordedBatch(commands, mintedByIndex, {
		beginBatch: async () => null,
		endBatch: async () => null,
		cancelBatch: async () => null,
		dispatchNative: async (cmd) => {
			mirror.dispatch(structuredClone(cmd));
			return true;
		},
		fetchNativeClips: async () => mirror.getState().clips,
	});

	assert.deepEqual(ranges(mirror.getState()), ranges(local.getState()), "both legs end with pre+post segments only");
	assert.ok(
		!Object.values(mirror.getState().clips).some((c) => c.display.from === 3000 && c.display.to === 7000),
		"no resurrected mid segment natively",
	);
});

test("rewriteCommandIds rewrites clipId and clipIds payload fields", () => {
	const map = new Map([["local-1", "native-1"]]);
	const del = deleteClips(["local-1", "keep"]);
	const rewritten = rewriteCommandIds(del, map) as { payload: { clipIds: string[] } };
	assert.deepEqual(rewritten.payload.clipIds, ["native-1", "keep"]);
});

test("matchMinted fails loudly when a native mint is missing (no silent divergence)", () => {
	const local = [{ id: "l1", desc: { trackId: "t", from: 0, to: 5, trimFrom: 0, trimTo: 5 } }];
	assert.throws(() => matchMinted(local, []), /minted no clip matching/);
});
