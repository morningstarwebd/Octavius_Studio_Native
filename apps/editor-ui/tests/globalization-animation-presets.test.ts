/**
 * Phase 6 — shared animation preset data.
 * Run with: node --import tsx --test tests/globalization-animation-presets.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	getKeyframeFor,
	KEYFRAME_FOR_PRESET,
	previewDurationCss,
} from "../src/lib/animation/presets";

test("getKeyframeFor: known presets map to live CSS keyframes", () => {
	assert.equal(getKeyframeFor("rotateIn"), "anim-rotate");
	assert.equal(getKeyframeFor("shakeVerticalOut"), "anim-shake-y");
	assert.equal(getKeyframeFor("unknown"), null);
});

test("KEYFRAME_FOR_PRESET is shared data, not per-UI copies", () => {
	assert.equal(KEYFRAME_FOR_PRESET.popIn, "anim-pop-bounce");
	assert.equal(KEYFRAME_FOR_PRESET.handwritingOut, "anim-handwriting");
});

test("previewDurationCss: loops use 1.2s, others clamp to 700ms", () => {
	assert.equal(previewDurationCss("loop"), "1.2s");
	assert.equal(previewDurationCss("in"), "700ms");
	assert.equal(previewDurationCss("out"), "700ms");
});
