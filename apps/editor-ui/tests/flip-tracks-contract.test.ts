/**
 * tests/flip-tracks-contract.test.ts
 *
 * Flip contract (plan V2 Phase 4: TS compile path emits what Rust already
 * evaluates — `project_to_state` passes flip_x/flip_y through, but
 * compile-scene.ts never emitted flip tracks, so a flipped clip previewed
 * unflipped in the TS path).
 *
 * THE CONTRACT:
 *   - compileVideoNode emits flipX/flipY property tracks (boolean → 0/1, so
 *     keyframed flips keep working through the numeric track type);
 *   - evaluateDynamic exposes flipX/flipY on the node state;
 *   - evaluateClipAtTime exposes flipX/flipY booleans on the transform.
 *
 * TDD: written BEFORE the emission exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/flip-tracks-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { compileScene, clearCompileCache } from "../src/features/editor/render/shared/compile-scene";
import { evaluateDynamic } from "../src/features/editor/render/shared/evaluate-dynamic";
import { evaluateClipAtTime } from "../src/features/editor/render/shared/preview-evaluation";
import type {
	EvaluationInput,
	EvaluableClip,
} from "../src/features/editor/render/shared/evaluation-input";
import type { ExportSnapshot } from "../src/features/editor/render/export/types";

function clip(flipX: boolean, flipY: boolean): EvaluableClip {
	return {
		id: "clip-1",
		type: "video",
		trackId: "track-1",
		display: { from: 0, to: 5000 },
		trim: { from: 0, to: 5000 },
		transform: {
			x: 0,
			y: 0,
			scaleX: 1,
			scaleY: 1,
			rotate: 0,
			opacity: 1,
			flipX,
			flipY,
			anchorX: 0.5,
			anchorY: 0.5,
		},
		details: { src: "test.mp4" },
		appliedEffects: [],
	} as EvaluableClip;
}

function inputFor(c: EvaluableClip): EvaluationInput {
	return {
		fps: 30,
		width: 1920,
		height: 1080,
		background: { type: "color", value: "#000000" },
		globalGrading: { enabled: false, params: {} },
		sceneRevision: { scene: 0, clips: new Map() },
		getActiveClips: (t: number) =>
			t >= c.display.from && t < c.display.to ? [c] : [],
		getAllClips: () => [c],
		getDuration: () => 5000,
		getTrackOrder: () => new Map([["track-1", 0]]),
		getTransitions: () => [],
		getKeyframes: () => undefined,
		getFonts: () => [],
	};
}

function snapshotFor(c: EvaluableClip): ExportSnapshot {
	return {
		version: 1,
		evaluatorVersion: 1,
		sceneRevision: 0,
		id: "test",
		name: "test",
		fps: 30,
		width: 1920,
		height: 1080,
		durationMs: 5000,
		startFrame: 0,
		endFrame: 150,
		totalFrames: 150,
		background: { type: "color", value: "#000000" },
		tracks: [
			{
				id: "track-1",
				type: "video",
				group: "video",
				name: "V1",
				order: 0,
				locked: false,
				muted: false,
				hidden: false,
				clipIds: ["clip-1"],
			},
		],
		clips: [c as unknown as ExportSnapshot["clips"][number]],
		transitions: [],
		keyframesByClip: {},
		fonts: [],
		globalGrading: { enabled: false, params: {} },
	};
}

test("compileVideoNode emits flipX/flipY tracks (boolean as 0/1)", () => {
	clearCompileCache();
	const scene = compileScene(inputFor(clip(true, false)));
	const node = scene.nodes.find((n) => n.id === "clip-1");
	assert.ok(node && node.kind === "video", "expected a compiled video node");
	assert.equal(
		(node.tracks as Record<string, { staticValue: number }>).flipX?.staticValue,
		1,
		"flipX:true must compile to track value 1",
	);
	assert.equal(
		(node.tracks as Record<string, { staticValue: number }>).flipY?.staticValue,
		0,
		"flipY:false must compile to track value 0",
	);
});

test("evaluateDynamic exposes flipX/flipY on the node state", () => {
	clearCompileCache();
	const scene = compileScene(inputFor(clip(true, false)));
	const frame = evaluateDynamic(scene, 1000);
	const state = frame.nodeStates.get("clip-1") as unknown as Record<string, unknown>;
	assert.equal(state?.flipX, 1, "dynamic state must carry flipX");
	assert.equal(state?.flipY, 0, "dynamic state must carry flipY");
});

test("evaluateClipAtTime exposes flipX/flipY booleans on the transform", () => {
	const c = clip(false, true);
	const evaled = evaluateClipAtTime(c as never, 1000, snapshotFor(c) as never);
	assert.equal(
		(evaled.transform as unknown as Record<string, unknown>).flipX,
		false,
	);
	assert.equal(
		(evaled.transform as unknown as Record<string, unknown>).flipY,
		true,
		"flipped clip must evaluate flipped",
	);
});
