/**
 * A1 — interpolation computes VALUES, holds discrete domains.
 * Run: node --import tsx --test tests/animation-core-interpolate.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	clamp01,
	interpolateValue,
	isDiscrete,
	lerp,
	lerpHexColor,
} from "../src/lib/animation/core/interpolate";

test("clamp01: bounds and non-finite input", () => {
	assert.equal(clamp01(-3), 0);
	assert.equal(clamp01(2), 1);
	assert.equal(clamp01(0.5), 0.5);
	assert.equal(clamp01(Number.NaN), 0);
});

test("lerp: endpoints and midpoint", () => {
	assert.equal(lerp(10, 20, 0), 10);
	assert.equal(lerp(10, 20, 1), 20);
	assert.equal(lerp(10, 20, 0.5), 15);
});

test("lerpHexColor: per-channel interpolation and rounding", () => {
	assert.equal(lerpHexColor("#000000", "#ffffff", 0.5), "#808080");
	assert.equal(lerpHexColor("#ff0000", "#00ff00", 0), "#ff0000");
	assert.equal(lerpHexColor("#ff0000", "#00ff00", 1), "#00ff00");
	assert.equal(lerpHexColor("#fff", "#000", 0.5), "#808080");
});

test("isDiscrete: booleans and enum strings are discrete, colors are not", () => {
	assert.equal(isDiscrete(true), true);
	assert.equal(isDiscrete("popIn"), true);
	assert.equal(isDiscrete("#ff0000"), false);
	assert.equal(isDiscrete(42), false);
});

test("interpolateValue: discrete domains HOLD at the left value", () => {
	assert.equal(interpolateValue(true, false, 1), true);
	assert.equal(interpolateValue("popIn", "fadeIn", 0.9), "popIn");
	assert.equal(interpolateValue(5, "fadeIn", 0.5), 5);
});

test("interpolateValue: numbers and colors interpolate", () => {
	assert.equal(interpolateValue(0, 100, 0.25), 25);
	assert.equal(interpolateValue("#000000", "#ffffff", 0.5), "#808080");
});
