/**
 * TL-D4 / B9: track locks are enforced at the reducer, not only in the UI.
 *
 * Mirrors the Rust scenarios in
 * `rust/engine/crates/octavius-core/src/reducer/locks.rs` so both reducers
 * keep the same policy: the facade sends commands to Rust even when the TS
 * leg declined, so a lock honoured by only one side is not a lock.
 *
 * Run with: node --import tsx --test tests/locked-track-authority.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	createEmptyProject,
	reducer,
} from "../src/features/editor/engine/engine-core";
import type { Clip, EditorCommand, Project } from "../src/features/editor/engine/engine-core";
import {
	addClip,
	applyEffect,
	deleteClips,
	linkClips,
	moveClip,
	removeTrack,
	setClipLabel,
	setFps,
	setKeyframeTrack,
	setPlayhead,
	setSelection,
	setZoom,
	splitClip,
	trimClip,
	updateDetails,
	updateTrack,
} from "../src/features/editor/engine/commands";
import { lockedContentTarget } from "../src/features/editor/engine/engine-core/locked-content";
import { planRippleSplits, planRippleShift } from "../src/features/editor/panels/source-monitor-edit";
import { planOverwriteCommands } from "../src/features/editor/timeline/timeline-overwrite";

const makeClip = (id: string, trackId: string): Clip => ({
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
} as unknown as Clip);

/** Project with one clip on V1, then V1 locked. */
function lockedProject(): { project: Project; v1: string } {
	const base = createEmptyProject();
	const v1 = Object.values(base.tracks).find((t) => t.type === "video")!.id;
	const project: Project = {
		...base,
		clips: { ...base.clips, c1: makeClip("c1", v1) },
		tracks: { ...base.tracks, [v1]: { ...base.tracks[v1], locked: true } },
	};
	return { project, v1 };
}

test("locked track blocks every clip mutation family (reducer-level)", () => {
	const { project, v1 } = lockedProject();
	const commands: EditorCommand[] = [
		moveClip("c1", 500),
		splitClip("c1", 500),
		trimClip("c1", { from: 0, to: 500 }),
		deleteClips(["c1"]),
		updateDetails("c1", { opacity: 50 }),
		applyEffect("c1", "brightness", {}),
		linkClips(["c1", "c1"]),
		setClipLabel("c1", "locked"),
		setKeyframeTrack("c1", "transform.x", { keyframes: [] } as never),
		addClip(makeClip("c2", v1)),
		removeTrack(v1),
	];
	for (const command of commands) {
		assert.equal(
			lockedContentTarget(project, command),
			v1,
			`expected ${command.type} to be blocked on the locked track`,
		);
		assert.equal(
			reducer(project, command),
			project,
			`${command.type} must not mutate a locked track`,
		);
	}
});

test("linked companion on a locked track blocks the named clip", () => {
	const base = createEmptyProject();
	const v1 = Object.values(base.tracks).find((t) => t.type === "video")!.id;
	const a2 = Object.values(base.tracks).find((t) => t.type === "audio")!.id;
	const project: Project = {
		...base,
		clips: {
			video: { ...makeClip("video", v1), linkGroupId: "g1" },
			audio: { ...makeClip("audio", a2), type: "audio", linkGroupId: "g1" },
		},
		tracks: { ...base.tracks, [v1]: { ...base.tracks[v1], locked: true } },
	};
	assert.equal(lockedContentTarget(project, deleteClips(["audio"])), v1);
});

test("operations that must stay available on a locked track", () => {
	const { project, v1 } = lockedProject();
	const allowed: EditorCommand[] = [
		updateTrack(v1, { locked: false }), // the way out of the lock
		setSelection(["c1"]),
		setPlayhead(500),
		setZoom(2),
		setFps(24),
	];
	for (const command of allowed) {
		assert.equal(
			lockedContentTarget(project, command),
			null,
			`must stay available on a locked track: ${command.type}`,
		);
	}
	// The unlock itself is actually applied.
	const unlocked = reducer(project, updateTrack(v1, { locked: false }));
	assert.equal(unlocked.tracks[v1].locked, false);
	assert.notEqual(unlocked, project);
});

test("unlocked track is not blocked", () => {
	const base = createEmptyProject();
	const v1 = Object.values(base.tracks).find((t) => t.type === "video")!.id;
	const project: Project = { ...base, clips: { c1: makeClip("c1", v1) } };
	assert.equal(lockedContentTarget(project, moveClip("c1", 500)), null);
	assert.notEqual(reducer(project, moveClip("c1", 500)), project);
});

test("source ripple planners skip locked tracks", () => {
	const clips = {
		straddle: { ...makeClip("straddle", "v1"), display: { from: 0, to: 2000 }, trim: { from: 0, to: 2000 } },
		onV1Later: { ...makeClip("onV1Later", "v1"), display: { from: 1200, to: 1500 }, trim: { from: 0, to: 300 } },
		crosser: { ...makeClip("crosser", "v2"), display: { from: 800, to: 1300 }, trim: { from: 0, to: 500 } },
		later: { ...makeClip("later", "v2"), display: { from: 1500, to: 2500 }, trim: { from: 0, to: 1000 } },
	} as unknown as Record<string, Clip>;
	const locked = (trackId: string) => trackId === "v1";
	// Splits: straddle (v1) is skipped while locked; crosser (v2) still splits.
	assert.equal(planRippleSplits(clips, [], 1000, locked).length, 1);
	assert.equal(planRippleSplits(clips, [], 1000, () => false).length, 2);
	// Shifts: later (v2) always; the v1 clip only when unlocked.
	assert.equal(planRippleShift(clips, [], 1000, 500, locked).length, 1);
	assert.equal(planRippleShift(clips, [], 1000, 500, () => false).length, 2);
});

test("overwrite planner never rewrites a link group with a locked member", () => {
	const base = createEmptyProject();
	const v1 = Object.values(base.tracks).find((t) => t.type === "video")!.id;
	const a1 = Object.values(base.tracks).find((t) => t.type === "audio")!.id;
	const moved = { ...makeClip("moved", v1), display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 } };
	const neighbor = { ...makeClip("neighbor", v1), display: { from: 1000, to: 2000 }, trim: { from: 0, to: 1000 }, linkGroupId: "g1" };
	const peer = { ...makeClip("peer", a1), type: "audio" as const, display: { from: 1000, to: 2000 }, trim: { from: 0, to: 1000 }, linkGroupId: "g1" };
	const state: Project = {
		...base,
		clips: { moved, neighbor, peer },
		tracks: { ...base.tracks, [a1]: { ...base.tracks[a1], locked: true } },
	};
	assert.equal(planOverwriteCommands(state, ["moved"]).length, 0);
	const unlocked: Project = { ...state, tracks: { ...state.tracks, [a1]: { ...base.tracks[a1], locked: false } } };
	assert.ok(planOverwriteCommands(unlocked, ["moved"]).length > 0);
});
