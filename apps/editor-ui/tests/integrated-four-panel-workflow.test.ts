/**
 * tests/integrated-four-panel-workflow.test.ts
 *
 * Integrated qualification (Phase A, in-process): one continuous workflow
 * across the four panels' state domains, driven through the REAL dispatch
 * facade and the REAL native content router (mailbox, classification and the
 * D16 dispatch-time snapshot included). The "native leg" is an injected invoke
 * that applies each serialized command to a second real EngineStore, so the
 * test proves the cross-panel command chain produces identical content state
 * on both legs, survives undo, and round-trips through persistence.
 *
 * What this does NOT prove: Rust reducer parity (pinned by the Rust contract
 * suites), DOM rendering, or decoder/preview output (Phase B shell run).
 *
 * RUN: node --import tsx --test tests/integrated-four-panel-workflow.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { EngineStore, createEmptyProject, createTrack } from "../src/features/editor/engine/engine-core";
import type { Clip, Project } from "../src/features/editor/engine/engine-core";
import {
	addClip,
	addTrack,
	deleteClips,
	moveClip,
	setMarkIn,
	setMarkOut,
	setKeyframeTrack,
	setPlayhead,
	setPlaying,
	splitClip,
	trimClip,
} from "../src/features/editor/engine/commands";
import { createEditorDispatcher } from "../src/features/editor/bridge/dispatch-facade";
import { createNativeContentRouter } from "../src/features/editor/bridge/native-content-driver";
import { clampPlayheadToContent } from "../src/features/editor/engine/engine-core";

function makeClip(id: string, type: Clip["type"], trackId: string, from: number, to: number, extra: Partial<Clip> = {}): Clip {
	return {
		id,
		name: id,
		type,
		trackId,
		display: { from, to },
		trim: { from: 0, to: to - from },
		transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
		details: {},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
		...extra,
	} as Clip;
}

function contentSlice(p: Project) {
	return JSON.stringify({ clips: p.clips, tracks: p.tracks, keyframesByClip: p.keyframesByClip });
}

test("integrated workflow: media -> source in/out -> timeline edit -> transport -> persistence", async () => {
	const initial = createEmptyProject() as Project;
	const ui = new EngineStore(initial);
	const nativeMirror = new EngineStore(structuredClone(initial) as Project);

	const routed: string[] = [];
	let fenceRev = 0;
	const router = createNativeContentRouter(async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
		if (command === "octavius_project_envelope") {
			return { fence: { epoch: "test-epoch", revision: fenceRev }, project: nativeMirror.getState() } as T;
		}
		if (command === "octavius_dispatch" || command === "octavius_dispatch_fenced") {
			routed.push(command);
			const cmd = (args as { command: never }).command;
			nativeMirror.dispatch(structuredClone(cmd));
			fenceRev += 1;
			if (command === "octavius_dispatch_fenced") {
				return {
					applied: true,
					fence: { epoch: "test-epoch", revision: fenceRev },
					receipt: { transaction: "tx", commandTag: "CMD", payloadDigest: 0, base: { epoch: "test-epoch", revision: fenceRev - 1 }, result: { epoch: "test-epoch", revision: fenceRev }, outcome: "committed" },
				} as T;
			}
			return true as T;
		}
		return null as T;
	});

	const dispatch = createEditorDispatcher(
		(command, opts) => ui.dispatch(command, opts),
		{
			isShell: () => true,
			isAuthority: () => false,
			router,
			reportError: (e) => { throw e; },
		},
	);

	// Canonical content compare: minted ids (split segments, link groups) are
	// replaced by clip names so the two legs can be compared after hops where
	// each reducer mints its own ids. Ranges, trims, tracks, locks and
	// keyframes are compared strictly.
	const canonicalSlice = (p: Project) => {
		const nameById = new Map(Object.values(p.clips).map((c) => [c.id, c.name]));
		const key = (id: string) => nameById.get(id) ?? id;
		return JSON.stringify({
			clips: Object.fromEntries(
				Object.values(p.clips)
					.map((c): [string, unknown] => [c.name, { ...c, id: c.name, linkGroupId: c.linkGroupId ? "linked" : c.linkGroupId }])
					.sort(([a], [b]) => a.localeCompare(b)),
			),
			tracks: Object.fromEntries(
				Object.entries(p.tracks).map(([tid, t]) => [
					tid,
					{ ...t, clipIds: t.clipIds.map(key) },
				]),
			),
			keyframesByClip: Object.fromEntries(
				Object.entries(p.keyframesByClip ?? {}).map(([cid, v]) => [key(cid), v]),
			),
		});
	};

	const assertConverged = (hop: string) => {
		assert.equal(
			canonicalSlice(ui.getState()),
			canonicalSlice(nativeMirror.getState()),
			`content state must converge after: ${hop}`,
		);
	};

	// -- Hop 1: Project Media -> timeline (linked A/V pair) ----------------
	const vTrack = createTrack("video", { name: "V1", order: 0 });
	const aTrack = createTrack("audio", { name: "A1", order: 1 });
	await dispatch(addTrack(vTrack));
	await dispatch(addTrack(aTrack));
	const video = makeClip("cv", "video", vTrack.id, 0, 10000, { linkGroupId: "g1" });
	const audio = makeClip("ca", "audio", aTrack.id, 0, 10000, { linkGroupId: "g1", type: "audio" });
	await dispatch(addClip(video));
	await dispatch(addClip(audio));
	assertConverged("linked A/V import");
	assert.ok(routed.length >= 4, "every content command reached the native leg");

	// -- Hop 2: Source Monitor in/out, then insert the window -------------
	await dispatch(setMarkIn(2000));
	await dispatch(setMarkOut(8000));
	assert.equal(ui.getState().ui.markIn, 2000);
	assert.equal(ui.getState().ui.markOut, 8000);
	await dispatch(trimClip("cv", { from: 0, to: 6000 }, { from: 2000, to: 8000 }));
	assert.deepEqual(ui.getState().clips["cv"].display, { from: 0, to: 6000 });
	assert.deepEqual(ui.getState().clips["cv"].trim, { from: 2000, to: 8000 });
	assertConverged("source-window trim");

	// -- Hop 3: Timeline edits (split, move, keyframe, delete) ------------
	await dispatch(splitClip("cv", 3000));
	// SPLIT_CLIP mints segment ids + link-group ids inside the reducer, so two
	// stores applying it independently generate different ids. In production
	// the native ids win at the next hydrate. Compare the id-free projection:
	// ranges, trims, tracks and membership must still be identical.
	const projection = (p: Project) =>
		JSON.stringify({
			clips: Object.values(p.clips)
				.map((c) => ({ t: c.trackId, ty: c.type, d: c.display, tr: c.trim, n: c.name }))
				.sort((a, b) => a.d.from - b.d.from || a.n.localeCompare(b.n)),
			tracks: Object.values(p.tracks)
				.map((t) => ({ n: t.name, ty: t.type, count: t.clipIds.length }))
				.sort((a, b) => a.n.localeCompare(b.n)),
		});
	assert.equal(projection(ui.getState()), projection(nativeMirror.getState()), "split projection converges (minted ids excluded)");
	const parts = Object.values(ui.getState().clips).filter((c) => String(c.name).startsWith("cv"));
	assert.equal(parts.length, 2, "split produced two video segments");

	// Keyframe written to a clip added after the split (stable id on both legs;
	// split-minted ids only unify at hydrate, by production design).
	const keyframed = makeClip("ck", "video", vTrack.id, 6000, 9000);
	await dispatch(addClip(keyframed));
	await dispatch(setKeyframeTrack("ck", "transform.x", { keyframes: [{ id: "k1", time: 1000, value: 0.5, interpolation: "linear" }] } as never));
	assertConverged("keyframe write");

	await dispatch(deleteClips(["ck"]));
	assert.equal(ui.getState().clips["ck"], undefined);
	assertConverged("keyframed clip delete");

	// Undo is local-stack authority in migration mode: the UI rewinds, the
	// mirror keeps the applied command (production native undo re-hydrates,
	// covered by the D3 runtime test). Assert the local rewind only.
	ui.undo();
	assert.ok(ui.getState().clips["ck"], "local undo restores the deleted clip");
	ui.redo();
	assert.equal(ui.getState().clips["ck"], undefined, "local redo re-deletes it");

	// -- Hop 4: Preview transport state ------------------------------------
	await dispatch(setPlayhead(4500));
	assert.equal(ui.getState().ui.playheadTime, 4500);
	await dispatch(setPlaying(true));
	assert.equal(ui.getState().ui.isPlaying, true);
	await dispatch(setPlayhead(999999));
	assert.equal(
		ui.getState().ui.playheadTime,
		clampPlayheadToContent(ui.getState(), 999999),
		"playhead clamps to content through the canonical helper",
	);

	// -- Hop 5: Persistence round-trip -------------------------------------
	const persisted = JSON.parse(JSON.stringify(ui.getState())) as Project;
	const reopened = new EngineStore(persisted);
	assert.equal(
		contentSlice(reopened.getState()),
		contentSlice(ui.getState()),
		"save/reopen preserves clips, tracks and keyframes byte-for-byte (JSON)",
	);
});

test("integrated workflow: a payload mutated after dispatch reaches the mirror unmutated (D16 in-chain)", async () => {
	const initial = createEmptyProject() as Project;
	const ui = new EngineStore(initial);
	const nativeMirror = new EngineStore(structuredClone(initial) as Project);
	let fenceRev2 = 0;
	const router = createNativeContentRouter(async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
		if (command === "octavius_project_envelope") {
			return { fence: { epoch: "test-epoch", revision: fenceRev2 }, project: nativeMirror.getState() } as T;
		}
		if (command === "octavius_dispatch") {
			nativeMirror.dispatch(structuredClone((args as { command: never }).command));
			return true as T;
		}
		if (command === "octavius_dispatch_fenced") {
			nativeMirror.dispatch(structuredClone((args as { command: never }).command));
			fenceRev2 += 1;
			return {
				applied: true,
				fence: { epoch: "test-epoch", revision: fenceRev2 },
				receipt: { transaction: "tx", commandTag: "CMD", payloadDigest: 0, base: { epoch: "test-epoch", revision: fenceRev2 - 1 }, result: { epoch: "test-epoch", revision: fenceRev2 }, outcome: "committed" },
			} as T;
		}
		return null as T;
	});
	const dispatch = createEditorDispatcher(
		(command, opts) => ui.dispatch(command, opts),
		{ isShell: () => true, isAuthority: () => false, router, reportError: (e) => { throw e; } },
	);

	const vTrack = createTrack("video", { name: "V1", order: 0 });
	await dispatch(addTrack(vTrack));
	const clip = makeClip("cv", "video", vTrack.id, 0, 5000);
	const pending = dispatch(addClip(clip));
	// Caller mutates its own object after dispatch, before the mailbox drains.
	clip.display.from = 7777;
	await pending;

	assert.equal(nativeMirror.getState().clips["cv"]?.display.from, 0, "native leg received the snapshot, not the mutation");
	// Frozen-command boundary (qualification fix): the facade snapshots at
	// entry, so the local leg is equally immune to post-dispatch mutation.
	// (Non-cloneable payloads keep the original reference — see
	// dispatch-facade.ts snapshotCommand.)
	assert.equal(ui.getState().clips["cv"].display.from, 0, "local leg applied the frozen snapshot, not the mutation");
});
