/**
 * Tests for AnimationOverlay — frame-based animation system.
 * Run with: node --import tsx --test tests/AnimationOverlay.test.ts
 *
 * Animations are now computed from playhead position as inline styles
 * (opacity, transform) instead of CSS animation properties. This makes
 * them fully scrub-compatible.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { getAnimationOverlayStyle } from "../src/features/editor/player/animated/AnimationOverlay";

const baseClip = {
	display: { from: 0, to: 1000 },
	details: {} as Record<string, unknown>,
};

test("returns empty style when no animations are configured", () => {
	const style = getAnimationOverlayStyle(baseClip, 500);
	assert.deepEqual(style, {});
});

test("fadeIn at start (progress=0) returns opacity 0", () => {
	const style = getAnimationOverlayStyle(
		{ ...baseClip, details: { animations: { in: { name: "fadeIn" } } } },
		0,
	);
	assert.equal(style.opacity, 0);
});

test("fadeIn at mid-progress returns partial opacity", () => {
	const style = getAnimationOverlayStyle(
		{ ...baseClip, details: { animations: { in: { name: "fadeIn" } } } },
		140, // 140ms into 280ms default animation = 50% progress
	);
	assert.ok((style.opacity as number) > 0, "opacity should be > 0 at mid-progress");
	assert.ok((style.opacity as number) < 1, "opacity should be < 1 at mid-progress");
});

test("fadeIn at end of animation returns opacity 1", () => {
	const style = getAnimationOverlayStyle(
		{ ...baseClip, details: { animations: { in: { name: "fadeIn" } } } },
		280, // past the default animation duration
	);
	assert.equal(style.opacity, 1);
});

test("slideUp at start returns opacity 0 and translateY offset", () => {
	const style = getAnimationOverlayStyle(
		{ ...baseClip, details: { animations: { in: { name: "slideUp" } } } },
		0,
	);
	assert.equal(style.opacity, 0);
	assert.ok(
		(style.transform as string).includes("translateY"),
		"should have translateY transform",
	);
});

test("loop animation returns a transform based on playhead position", () => {
	const style = getAnimationOverlayStyle(
		{
			...baseClip,
			details: { animations: { loop: { name: "spin" } } },
		},
		500,
	);
	assert.ok(style.transform, "loop should return a transform");
});

test("returns empty for unknown animation name", () => {
	const style = getAnimationOverlayStyle(
		{
			...baseClip,
			details: { animations: { in: { name: "thisDoesNotExist" } } },
		},
		0,
	);
	assert.deepEqual(style, {});
});

test("prefers `in` over `loop` when both are set and playhead is in the first half", () => {
	const style = getAnimationOverlayStyle(
		{
			...baseClip,
			details: {
				animations: {
					in: { name: "fadeIn" },
					loop: { name: "spin" },
				},
			},
		},
		0,
	);
	// Should use fadeIn (opacity-based) not spin (transform-based)
	assert.equal(style.opacity, 0);
	assert.ok(!style.transform?.includes("rotate"), "should not use spin transform");
});

test("falls back to `loop` when playhead is past the in window", () => {
	const style = getAnimationOverlayStyle(
		{
			...baseClip,
			details: {
				animations: {
					in: { name: "fadeIn" },
					loop: { name: "spin" },
				},
			},
		},
		900, // past the in window (which ends at ~500ms)
	);
	assert.ok(style.transform, "should use loop transform");
});

test("reverse direction inverts the animation", () => {
	// Use playhead=125 (not 250) because easeOutCubic is symmetric at t=0.5
	const normal = getAnimationOverlayStyle(
		{ ...baseClip, details: { animations: { in: { name: "slideUp", direction: "normal" } } } },
		125,
	);
	const reversed = getAnimationOverlayStyle(
		{ ...baseClip, details: { animations: { in: { name: "slideUp", direction: "reverse" } } } },
		125,
	);
	// At non-symmetric progress, reversed should differ from normal
	assert.notDeepEqual(normal, reversed, "reversed animation should differ from normal");
});
