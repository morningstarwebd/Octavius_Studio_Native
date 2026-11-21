/**
 * A1 — easing evaluates PROGRESS only, with domain-specific authorities.
 * Run: node --import tsx --test tests/animation-core-easing.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	evaluateEase,
	UnknownEasingError,
	type EaseSpec,
} from "../src/lib/animation/core/easing";
import { evaluatePreset } from "../src/features/editor/curves/easing-wasm";
import { applyTransitionEasing } from "../src/features/editor/transitions/easing";

test("linear: exact identity and clamped bounds", () => {
	const spec: EaseSpec = { kind: "linear" };
	assert.equal(evaluateEase(spec, 0), 0);
	assert.equal(evaluateEase(spec, 0.37), 0.37);
	assert.equal(evaluateEase(spec, 1), 1);
	assert.equal(evaluateEase(spec, 4), 1);
	assert.equal(evaluateEase(spec, -2), 0);
});

test("bezier: delegates to the WASM-pinned solver (no new math)", () => {
	const points = [0.42, 0, 0.58, 1] as const;
	const spec: EaseSpec = { kind: "bezier", points };
	for (const t of [0, 0.13, 0.5, 0.81, 1]) {
		assert.equal(
			evaluateEase(spec, t),
			evaluatePreset("easeInOut", undefined, t),
			`bezier parity at t=${t}`,
		);
	}
});

test("preset: delegates to the authoritative preset evaluator", () => {
	const spec: EaseSpec = { kind: "preset", id: "cubicOut" };
	for (const t of [0, 0.25, 0.5, 1]) {
		assert.equal(evaluateEase(spec, t), evaluatePreset("cubicOut", undefined, t));
	}
});

test("transition: damped-cosine spring stays distinct from physical spring", () => {
	const transition: EaseSpec = { kind: "transition", id: "spring" };
	const physical: EaseSpec = { kind: "spring" };
	const a = evaluateEase(transition, 0.5);
	const b = evaluateEase(physical, 0.5);
	assert.equal(a, applyTransitionEasing(0.5, "spring"));
	assert.ok(a > 1, "damped cosine overshoots above 1");
	assert.notEqual(a, b, "the two 'spring' domains must not collapse");
});

test("unknown preset fails closed with a typed error", () => {
	assert.throws(
		() => evaluateEase({ kind: "preset", id: "notARealEase" }, 0.5),
		(err: unknown) => err instanceof UnknownEasingError && err.id === "notARealEase",
	);
});

test("non-finite time yields 0 rather than propagating NaN", () => {
	assert.equal(evaluateEase({ kind: "linear" }, Number.NaN), 0);
	assert.equal(evaluateEase({ kind: "linear" }, Number.POSITIVE_INFINITY), 0);
});
