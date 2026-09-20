/**
 * tests/caption-node-contract.test.ts
 *
 * Caption-node contract (plan V2 Phase 4: the TS compile path emits what Rust
 * already evaluates — Rust renders caption blocks with full transforms).
 *
 * THE CONTRACT:
 *   - compileCaptionNode emits scaleX/scaleY/rotate/flipX/flipY property tracks
 *     (not just x/y/opacity), so caption transforms survive compilation;
 *   - evaluateDynamic exposes them on caption node states;
 *   - layoutMode is read from details.wordBehavior (validated against the node
 *     union, default straight) instead of hardcoded "straight", so break
 *     layouts are not silently flattened in the IR.
 *
 * TDD: written BEFORE the emission exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/caption-node-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { compileScene, clearCompileCache } from "../src/features/editor/render/shared/compile-scene";
import { evaluateDynamic } from "../src/features/editor/render/shared/evaluate-dynamic";
import type {
	EvaluationInput,
	EvaluableClip,
} from "../src/features/editor/render/shared/evaluation-input";

function captionClip(overrides?: {
	layoutMode?: unknown;
	transform?: Record<string, number | boolean>;
}): EvaluableClip {
	return {
		id: "cap-1",
		type: "caption",
		trackId: "track-1",
		display: { from: 0, to: 5000 },
		trim: { from: 0, to: 5000 },
		transform: {
			x: 10,
			y: 20,
			scaleX: 2,
			scaleY: 3,
			rotate: 30,
			opacity: 0.9,
			flipX: true,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
			...(overrides?.transform ?? {}),
		},
		details: {
			words: [{ word: "hi", start: 0, end: 1000 }],
			wordBehavior: { layoutMode: overrides?.layoutMode ?? "straight" },
		},
		appliedEffects: [],
	} as unknown as EvaluableClip;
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

type NumTrack = { staticValue: number };

test("compileCaptionNode emits full transform tracks", () => {
	clearCompileCache();
	const scene = compileScene(inputFor(captionClip()));
	const node = scene.nodes.find((n) => n.id === "cap-1");
	assert.ok(node && node.kind === "caption", "expected a compiled caption node");
	const tracks = node.tracks as unknown as Record<string, NumTrack>;
	assert.equal(tracks.scaleX?.staticValue, 2, "caption scaleX must survive compilation");
	assert.equal(tracks.scaleY?.staticValue, 3, "caption scaleY must survive compilation");
	assert.equal(tracks.rotate?.staticValue, 30, "caption rotate must survive compilation");
	assert.equal(tracks.flipX?.staticValue, 1, "caption flipX must survive compilation");
	assert.equal(tracks.flipY?.staticValue, 0, "caption flipY must survive compilation");
});

test("evaluateDynamic exposes caption scale/rotate/flip on the node state", () => {
	clearCompileCache();
	const scene = compileScene(inputFor(captionClip()));
	const state = evaluateDynamic(scene, 1000).nodeStates.get("cap-1") as unknown as
		| Record<string, unknown>
		| undefined;
	assert.equal(state?.scaleX, 2);
	assert.equal(state?.scaleY, 3);
	assert.equal(state?.rotate, 30);
	assert.equal(state?.flipX, 1);
	assert.equal(state?.flipY, 0);
});

test("layoutMode follows details.wordBehavior instead of hardcoded straight", () => {
	clearCompileCache();
	const node = compileScene(inputFor(captionClip({ layoutMode: "break" }))).nodes.find(
		(n) => n.id === "cap-1",
	);
	assert.ok(node && node.kind === "caption");
	assert.equal(
		(node as unknown as { layoutMode: string }).layoutMode,
		"break",
		"break layouts must not be flattened to straight in the IR",
	);
});

test("layoutMode falls back to straight on unknown values", () => {
	clearCompileCache();
	const node = compileScene(inputFor(captionClip({ layoutMode: "sideways" }))).nodes.find(
		(n) => n.id === "cap-1",
	);
	assert.ok(node && node.kind === "caption");
	assert.equal(
		(node as unknown as { layoutMode: string }).layoutMode,
		"straight",
		"unknown layout modes must degrade to straight, never leak strings",
	);
});
