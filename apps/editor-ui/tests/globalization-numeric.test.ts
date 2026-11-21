/**
 * Phase 1 — shared numeric primitives.
 * Pins the exact behavior that was previously private to numeric-field.tsx
 * and duplicated in timeline/keyframe code.
 *
 * Run with: node --import tsx --test tests/globalization-numeric.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	clamp,
	formatNumber,
	kfEpsilon,
	precisionFromStep,
	roundPx2,
} from "../src/lib/numeric";

test("clamp: keeps value inside bounds and allows infinite bounds", () => {
	assert.equal(clamp(5, 0, 10), 5);
	assert.equal(clamp(-1, 0, 10), 0);
	assert.equal(clamp(11, 0, 10), 10);
	assert.equal(clamp(42), 42);
});

test("precisionFromStep: matches numeric-field derivation", () => {
	assert.equal(precisionFromStep(1), 0);
	assert.equal(precisionFromStep(0.1), 1);
	assert.equal(precisionFromStep(0.001), 3);
	assert.equal(precisionFromStep(0.000001), 4); // capped
});

test("formatNumber: integer precision rounds, decimals trim trailing zeros", () => {
	assert.equal(formatNumber(1.6, 0), "2");
	assert.equal(formatNumber(1.5, 1), "1.5");
	assert.equal(formatNumber(1.5, 2), "1.5");
	assert.equal(formatNumber(100, 2), "100");
});

test("formatNumber: non-finite input becomes 0, clamp applies before format", () => {
	assert.equal(formatNumber(Number.NaN, 2), "0");
	assert.equal(formatNumber(Number.POSITIVE_INFINITY, 2), "0");
	assert.equal(formatNumber(150, 0, 0, 100), "100");
});

test("roundPx2: two-decimal pixel quantization", () => {
	assert.equal(roundPx2(12.345), 12.35);
	assert.equal(roundPx2(12.344), 12.34);
});

test("kfEpsilon: floor of 8ms, halves with frame rate", () => {
	assert.equal(kfEpsilon(30), 1000 / 30 / 2);
	assert.equal(kfEpsilon(60), 1000 / 60 / 2);
	assert.equal(kfEpsilon(240), 8); // floor wins
	assert.equal(kfEpsilon(0), 500); // fps guarded to 1 ⇒ 1000/1/2
});
