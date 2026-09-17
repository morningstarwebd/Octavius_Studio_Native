/**
 * Tests for the CSS keyframe animation system and frame-based animations.
 * Run with: node --import tsx --test tests/css-keyframes.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	getKeyframeFor,
	computeAnimationStyle,
	computeFrameBasedStyle,
	resolveGalleryAnimation,
} from "../src/features/editor/player/animated/css-keyframes";

// ── Legacy getKeyframeFor tests (kept for backward compatibility) ──

test("getKeyframeFor: in/out presets map to the right keyframe", () => {
	assert.equal(getKeyframeFor("in", "fadeIn"), "anim-fade");
	assert.equal(getKeyframeFor("out", "fadeOut"), "anim-fade");
	assert.equal(getKeyframeFor("in", "scaleIn"), "anim-pop");
	assert.equal(getKeyframeFor("out", "scaleOut"), "anim-pop");
	assert.equal(getKeyframeFor("in", "slideInRight"), "anim-slide-right");
	assert.equal(getKeyframeFor("out", "slideOutLeft"), "anim-slide-left");
	assert.equal(getKeyframeFor("in", "slideInTop"), "anim-slide-top");
	assert.equal(getKeyframeFor("in", "slideInBottom"), "anim-slide-bottom");
	assert.equal(getKeyframeFor("in", "typeWriterIn"), "anim-typewriter");
});

test("getKeyframeFor: loop presets map to the right keyframe", () => {
	assert.equal(getKeyframeFor("loop", "pulseAnimationLoop"), "anim-pulse-loop");
	assert.equal(getKeyframeFor("loop", "waveAnimationLoop"), "anim-wave-loop");
	assert.equal(getKeyframeFor("loop", "heartbeatAnimationLoop"), "anim-heartbeat-loop");
	assert.equal(getKeyframeFor("loop", "spinAnimationLoop"), "anim-spin-loop");
});

test("getKeyframeFor: unknown preset returns null", () => {
	assert.equal(getKeyframeFor("in", "notARealPreset"), null);
	assert.equal(getKeyframeFor("out", "notARealPreset"), null);
	assert.equal(getKeyframeFor("loop", "notARealPreset"), null);
});

test("getKeyframeFor: convenience aliases for subtitle tab", () => {
	assert.equal(getKeyframeFor("in", "popIn"), "anim-pop-bounce");
	assert.equal(getKeyframeFor("in", "handwritingIn"), "anim-handwriting");
});

// ── Frame-based animation tests ──

test("computeFrameBasedStyle: fadeIn at progress=0 returns opacity 0", () => {
	const style = computeFrameBasedStyle("fadeIn", 0);
	assert.equal(style.opacity, 0);
});

test("computeFrameBasedStyle: fadeIn at progress=1 returns opacity 1", () => {
	const style = computeFrameBasedStyle("fadeIn", 1);
	assert.equal(style.opacity, 1);
});

test("computeFrameBasedStyle: fadeIn at progress=0.5 returns partial opacity", () => {
	const style = computeFrameBasedStyle("fadeIn", 0.5);
	assert.ok((style.opacity as number) > 0, "opacity should be > 0");
	assert.ok((style.opacity as number) < 1, "opacity should be < 1");
});

test("computeFrameBasedStyle: slideUp includes opacity and translateY", () => {
	const start = computeFrameBasedStyle("slideUp", 0);
	const end = computeFrameBasedStyle("slideUp", 1);
	assert.equal(start.opacity, 0);
	assert.ok((start.transform as string).includes("translateY"));
	assert.equal(end.opacity, 1);
	assert.ok((end.transform as string).includes("translateY(0px)"));
});

test("computeFrameBasedStyle: slideDown goes from negative Y to 0", () => {
	const start = computeFrameBasedStyle("slideDown", 0);
	assert.ok((start.transform as string).includes("translateY(-60px)"));
});

test("computeFrameBasedStyle: slideLeft goes from positive X to 0", () => {
	const start = computeFrameBasedStyle("slideLeft", 0);
	assert.ok((start.transform as string).includes("translateX(60px)"));
});

test("computeFrameBasedStyle: slideRight goes from negative X to 0", () => {
	const start = computeFrameBasedStyle("slideRight", 0);
	assert.ok((start.transform as string).includes("translateX(-60px)"));
});

test("computeFrameBasedStyle: zoomIn scales from 0.85 to 1", () => {
	const start = computeFrameBasedStyle("zoomIn", 0);
	const end = computeFrameBasedStyle("zoomIn", 1);
	assert.equal(start.opacity, 0);
	assert.ok((start.transform as string).includes("scale(0.85)"));
	assert.equal(end.opacity, 1);
	assert.ok((end.transform as string).includes("scale(1)"));
});

test("computeFrameBasedStyle: typewriter uses clip-path", () => {
	const start = computeFrameBasedStyle("typewriter", 0);
	const end = computeFrameBasedStyle("typewriter", 1);
	assert.equal(start.opacity, 1);
	assert.ok((start.clipPath as string).includes("100%"));
	assert.ok((end.clipPath as string).includes("0%"));
});

test("computeFrameBasedStyle: rotation rotates from -12 to 0", () => {
	const start = computeFrameBasedStyle("rotation", 0);
	const end = computeFrameBasedStyle("rotation", 1);
	assert.ok((start.transform as string).includes("rotate(-12deg)"));
	assert.ok((end.transform as string).includes("rotate(0deg)"));
});

test("computeFrameBasedStyle: flipEntry rotates Y from -35 to 0", () => {
	const start = computeFrameBasedStyle("flipEntry", 0);
	const end = computeFrameBasedStyle("flipEntry", 1);
	assert.ok((start.transform as string).includes("rotateY(-35deg)"));
	assert.ok((end.transform as string).includes("rotateY(0deg)"));
});

test("computeFrameBasedStyle: spin loop rotates 0 to 360 over progress", () => {
	const start = computeFrameBasedStyle("spin", 0);
	const mid = computeFrameBasedStyle("spin", 0.5);
	const end = computeFrameBasedStyle("spin", 1);
	assert.ok((start.transform as string).includes("rotate(0deg)"));
	assert.ok((mid.transform as string).includes("rotate(180deg)"));
	assert.ok((end.transform as string).includes("rotate(360deg)"));
});

test("computeFrameBasedStyle: flip loop rotates Y 0 to 360 over progress", () => {
	const start = computeFrameBasedStyle("flip", 0);
	const end = computeFrameBasedStyle("flip", 1);
	assert.ok((start.transform as string).includes("rotateY(0deg)"));
	assert.ok((end.transform as string).includes("rotateY(360deg)"));
});

test("computeFrameBasedStyle: reverse flag inverts the animation", () => {
	// Use progress=0.25 (not 0.5) because easeOut is symmetric at t=0.5
	const normal = computeFrameBasedStyle("fadeIn", 0.25, false);
	const reversed = computeFrameBasedStyle("fadeIn", 0.25, true);
	// For fadeIn, reverse means t=0.75 instead of t=0.25, so opacity is higher
	assert.ok(
		(normal.opacity as number) < (reversed.opacity as number),
		"reversed opacity should be higher at mid-progress",
	);
});

test("computeFrameBasedStyle: clamps progress outside 0-1", () => {
	const below = computeFrameBasedStyle("fadeIn", -0.5);
	const above = computeFrameBasedStyle("fadeIn", 1.5);
	assert.equal(below.opacity, 0);
	assert.equal(above.opacity, 1);
});

test("computeFrameBasedStyle: unknown animation returns empty object", () => {
	const style = computeFrameBasedStyle("notARealAnimation", 0.5);
	assert.deepEqual(style, {});
});

test("resolveGalleryAnimation: maps gallery keys to frame-based names", () => {
	assert.equal(resolveGalleryAnimation("fadeIn"), "fadeIn");
	assert.equal(resolveGalleryAnimation("slideUp"), "slideUp");
	assert.equal(resolveGalleryAnimation("popUp"), "popUp");
	assert.equal(resolveGalleryAnimation("zoomIn"), "zoomIn");
	assert.equal(resolveGalleryAnimation("typewriter"), "typewriter");
	assert.equal(resolveGalleryAnimation("spin"), "spin");
	assert.equal(resolveGalleryAnimation("flip"), "flip");
	assert.equal(resolveGalleryAnimation("rotation"), "rotation");
});

test("resolveGalleryAnimation: maps legacy names", () => {
	assert.equal(resolveGalleryAnimation("slideInRight"), "slideRight");
	assert.equal(resolveGalleryAnimation("scaleIn"), "zoomIn");
	assert.equal(resolveGalleryAnimation("popIn"), "popUp");
});

test("resolveGalleryAnimation: returns null for unknown names", () => {
	assert.equal(resolveGalleryAnimation("notARealPreset"), null);
});