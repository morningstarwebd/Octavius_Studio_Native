/**
 * transition-easing-parity.test.ts
 *
 * The transition easing contract has ONE implementation, and the TypeScript
 * side is pinned to the SAME golden vectors as the native Rust evaluator
 * (`ner-evaluation/src/transition_eval.rs::apply_easing`).
 *
 * Why a parity fixture and not a shared implementation: Rust and TypeScript
 * cannot literally share one function without a build-time codegen step, and
 * the two languages MUST agree numerically or the browser preview and the
 * Program Monitor draw different blend curves for the same transition.
 *
 * The history this prevents: the engine and the preview context used the
 * smoothstep `ease-in-out` (3t² − 2t³), the WebGL transition engine and the
 * legacy executor used the QUADRATIC one (2t² below the midpoint), and the
 * legacy executor had no `spring` case at all — so an easing the UI offers
 * as "Spring" was silently rendered linear.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  applyTransitionEasing,
  isTransitionEasing,
  TRANSITION_EASINGS,
} from "../src/features/editor/transitions/easing";

/** The golden vectors, identical to the Rust test's. */
const T = [0, 0.25, 0.5, 0.75, 1];

function close(actual: number, expected: number, label: string): void {
	assert.ok(
		Math.abs(actual - expected) < 1e-12,
		`${label}: got ${actual}, expected ${expected}`,
	);
}

test("linear is the identity", () => {
	for (const t of T) close(applyTransitionEasing(t, "linear"), t, `linear(${t})`);
});

test("ease-in is t²", () => {
	for (const t of T) close(applyTransitionEasing(t, "ease-in"), t * t, `ease-in(${t})`);
});

test("ease-out is 1 − (1 − t)²", () => {
	for (const t of T) {
		close(applyTransitionEasing(t, "ease-out"), 1 - (1 - t) * (1 - t), `ease-out(${t})`);
	}
});

test("ease-in-out is the SMOOTHSTEP 3t² − 2t³", () => {
	for (const t of T) {
		close(
			applyTransitionEasing(t, "ease-in-out"),
			3 * t * t - 2 * t * t * t,
			`ease-in-out(${t})`,
		);
	}
	// The distinguishing value: smoothstep gives 0.15625 at 0.25, where the
	// quadratic ease-in-out would give 0.125.
	close(applyTransitionEasing(0.25, "ease-in-out"), 0.15625, "ease-in-out(0.25)");
});

test("ease-in-out-cubic is 4t³ then 1 − (−2t + 2)³/2", () => {
	for (const t of T) {
		const want = t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
		close(applyTransitionEasing(t, "ease-in-out-cubic"), want, `ease-in-out-cubic(${t})`);
	}
});

test("spring is 1 − cos(2.5πt)·e^(−4t)", () => {
	for (const t of T) {
		const want = 1 - Math.cos(t * Math.PI * 2.5) * Math.exp(-t * 4);
		close(applyTransitionEasing(t, "spring"), want, `spring(${t})`);
	}
});

test("an unknown easing falls through unchanged, never into another curve", () => {
	for (const t of T) {
		close(applyTransitionEasing(t, "not-an-easing"), t, "unknown easing");
		close(applyTransitionEasing(t, undefined), t, "absent easing");
		close(applyTransitionEasing(t, null), t, "null easing");
	}
});

test("progress outside [0, 1] is clamped", () => {
	close(applyTransitionEasing(-1, "linear"), 0, "clamped low");
	close(applyTransitionEasing(2, "linear"), 1, "clamped high");
});

test("every easing the UI offers is defined by the contract", () => {
	// The registry's easing control offers Linear, Ease In, Ease Out, Ease
	// In Out and Spring. All five must be implemented — an offered easing
	// that is not implemented is silently coerced to linear.
	for (const easing of ["linear", "ease-in", "ease-out", "ease-in-out", "spring"]) {
		assert.ok(isTransitionEasing(easing), `${easing} must be a defined easing`);
		assert.ok(
			TRANSITION_EASINGS.includes(easing as never),
			`${easing} must be in the contract's list`,
		);
	}
	// And the spring curve is genuinely different from linear — if it were
	// missing, this would still pass, so check the value too.
	assert.notEqual(applyTransitionEasing(0.3, "spring"), applyTransitionEasing(0.3, "linear"));
});
