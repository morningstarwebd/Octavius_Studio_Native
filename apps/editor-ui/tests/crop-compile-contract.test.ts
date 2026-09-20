/**
 * tests/crop-compile-contract.test.ts
 *
 * Crop contract (plan V2 Phase 4: compileVideoNode hardcoded `crop: null`,
 * dropping real crop state the modal/AI tools wrote and Rust already
 * canonicalizes in scene.rs `canonical_details`).
 *
 * THE CONTRACT (mirrors Rust canonical_details exactly):
 *   - new-style details.cropTop/Right/Bottom/Left are percentages 0–100
 *     (transform-tools description) → node fractions 0–1;
 *   - legacy details.crop{x,y,width,height} object → fractions against source
 *     dims (details.width/height, else resolved box), same formulas as Rust;
 *   - absent/all-zero/non-finite → null (preserves the no-crop fast path);
 *   - values clamped to 0–1.
 *
 * TDD: written BEFORE the emission exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/crop-compile-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { compileScene, clearCompileCache } from "../src/features/editor/render/shared/compile-scene";
import type {
	EvaluationInput,
	EvaluableClip,
} from "../src/features/editor/render/shared/evaluation-input";

function clip(details: Record<string, unknown>): EvaluableClip {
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
			flipX: false,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
		},
		details: { src: "test.mp4", ...details },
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

type Crop = { top: number; right: number; bottom: number; left: number } | null;

function compiledCrop(details: Record<string, unknown>): Crop {
	clearCompileCache();
	const node = compileScene(inputFor(clip(details))).nodes.find((n) => n.id === "clip-1");
	assert.ok(node && node.kind === "video", "expected a compiled video node");
	return (node as unknown as { crop: Crop }).crop;
}

test("no crop state compiles to null (fast path preserved)", () => {
	assert.equal(compiledCrop({}), null);
	assert.equal(compiledCrop({ cropTop: 0, cropRight: 0, cropBottom: 0, cropLeft: 0 }), null);
});

test("new-style percent keys compile to fractions (Rust /100 parity)", () => {
	const crop = compiledCrop({ cropTop: 10, cropRight: 20, cropBottom: 30, cropLeft: 40 });
	assert.deepEqual(crop, { top: 0.1, right: 0.2, bottom: 0.3, left: 0.4 });
});

test("legacy crop object converts against source dims (Rust formula parity)", () => {
	// x=192/1920 → left 0.1; y=108/1080 → top 0.1; right=(1920-(192+1536))/1920=0.1.
	const crop = compiledCrop({
		width: 1920,
		height: 1080,
		crop: { x: 192, y: 108, width: 1536, height: 864 },
	});
	assert.ok(crop, "expected a crop");
	for (const [k, v] of Object.entries(crop)) {
		assert.ok(Math.abs((v as number) - 0.1) < 1e-9, `${k} should be 0.1, got ${v}`);
	}
});

test("non-finite and out-of-range values are sanitized, never leak", () => {
	const crop = compiledCrop({ cropTop: Number.NaN, cropLeft: 250 });
	assert.ok(crop, "expected a crop (left survives)");
	assert.equal(crop!.top, 0, "NaN must degrade to 0");
	assert.equal(crop!.left, 1, "250% must clamp to 1");
});
