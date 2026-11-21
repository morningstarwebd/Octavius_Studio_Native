/**
 * A3 — domain adapters preserve authoritative math.
 * Run: node --import tsx --test tests/animation-adapters.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Easing } from "remotion";
import { evaluateEase } from "../src/lib/animation/core/easing";
import {
	UnsupportedRemotionEasingError,
	isSupportedRemotionEasing,
	remotionEasingToSpec,
} from "../src/lib/animation/adapters/remotion";
import {
	isKnownWasmPreset,
	wasmPresetToEaseSpec,
} from "../src/lib/animation/adapters/wasm";
import {
	evaluateKeyframeSegment,
	keyframeSegmentToSpec,
} from "../src/lib/animation/adapters/keyframe";
import {
	segmentProgress,
	type Keyframe,
} from "../src/features/editor/engine/keyframe-engine/part_01";
import { evaluatePreset } from "../src/features/editor/curves/easing-wasm";

const close = (a: number, b: number, eps = 1e-5) =>
	assert.ok(Math.abs(a - b) <= eps, `${a} ≈ ${b}`);

test("WASM adapter: preset spec evaluates identically to the authority", () => {
	assert.equal(isKnownWasmPreset("cubicOut"), true);
	assert.equal(isKnownWasmPreset("notAPreset"), false);
	const spec = wasmPresetToEaseSpec("cubicOut");
	for (const t of [0, 0.25, 0.5, 1]) {
		assert.equal(evaluateEase(spec, t), evaluatePreset("cubicOut", undefined, t));
	}
});

test("Remotion adapter: exact parity on verified names", () => {
	const pairs: ReadonlyArray<[string, (t: number) => number]> = [
		["linear", Easing.linear],
		["ease", Easing.ease],
		["quad", Easing.quad],
		["cubic", Easing.cubic],
		["sin", Easing.sin],
	];
	for (const [name, authoritative] of pairs) {
		const spec = remotionEasingToSpec(name);
		for (const t of [0, 0.2, 0.5, 0.8, 1]) {
			close(evaluateEase(spec, t), authoritative(t), 1e-4);
		}
	}
});

test("Remotion adapter: unsupported names fail closed", () => {
	assert.equal(isSupportedRemotionEasing("in"), false);
	assert.throws(
		() => remotionEasingToSpec("in"),
		(err: unknown) => err instanceof UnsupportedRemotionEasingError && err.easingName === "in",
	);
});

test("keyframe adapter: holds and bezier handles survive unchanged", () => {
	const hold0: Keyframe = { id: "a", time: 0, value: true, interpolation: "hold" };
	const hold1: Keyframe = { id: "b", time: 100, value: false, interpolation: "linear" };
	const holdSpec = keyframeSegmentToSpec(hold0, hold1);
	assert.equal(holdSpec.interpolation, "hold");
	assert.equal(holdSpec.discrete, true);
	assert.deepEqual(holdSpec.ease, { kind: "linear" });

	const k0: Keyframe = {
		id: "c", time: 0, value: 0, interpolation: "bezier", outHandle: [0.42, 0],
	};
	const k1: Keyframe = {
		id: "d", time: 1000, value: 100, interpolation: "linear", inHandle: [0.58, 1],
	};
	const spec = keyframeSegmentToSpec(k0, k1);
	assert.deepEqual(spec.ease, { kind: "bezier", points: [0.42, 0, 0.58, 1] });
	for (const u of [0, 0.25, 0.5, 1]) {
		assert.equal(evaluateKeyframeSegment(k0, k1, u), segmentProgress(k0, k1, u));
	}
});

test("kfEpsilon duplicates are migrated to the global", () => {
	const files = [
		"src/features/editor/panels/keyframe-editor-strip.tsx",
		"src/features/editor/panels/keyframe-panel.tsx",
		"src/features/editor/panels/components/selected-keyframe-detail.tsx",
	];
	for (const file of files) {
		const code = readFileSync(file, "utf8");
		assert.match(code, /import\s*\{\s*kfEpsilon\s*\}\s*from\s*"@\/lib\/numeric"/, file);
		assert.doesNotMatch(code, /Math\.max\(8,\s*1000\s*\/.*fps/, file);
	}
});
