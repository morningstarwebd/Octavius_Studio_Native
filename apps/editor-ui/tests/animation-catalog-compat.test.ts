/**
 * A2 — catalog values and legacy aliases preserve MEANING.
 * Source-contract checks pin the catalog to the real authorities until A3
 * adapters make those authorities consume the catalog directly.
 * Run: node --import tsx --test tests/animation-catalog-compat.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
	CAPTION_ENTRY_KEYS,
	CLIP_ANIMATIONS,
	getClipAnimation,
	getPanelAnimation,
	PANEL_ANIMATIONS,
} from "../src/lib/animation/catalog";
import { resolveCaptionEntry, resolveCaptionSpec } from "../src/lib/animation/alias";

const GALLERY_SRC = "src/features/editor/panels/animation-gallery-panel/part_01.tsx";
const GENIE_SRC = "src/features/editor/panels/genie-animation.ts";
const CAPTION_TYPES_SRC = "src/features/editor/data/caption-template-types.ts";

test("clip catalog preserves exact source values", () => {
	assert.deepEqual(getClipAnimation("slideUp"), {
		domain: "clip",
		key: "slideUp",
		keyframe: "anim-slide-bottom",
		category: "slide",
		durationMs: 250,
		staggerMs: 40,
	});
	assert.equal(getClipAnimation("spin")?.loop, true);
	assert.equal(getClipAnimation("slideDown")?.direction, "reverse");
	assert.equal(getClipAnimation("missing"), undefined);
});

test("source contract: every catalog clip entry matches the gallery source", () => {
	const src = readFileSync(GALLERY_SRC, "utf8");
	for (const spec of CLIP_ANIMATIONS) {
		assert.ok(src.includes(`key: "${spec.key}"`), `${spec.key} key exists in source`);
		assert.ok(src.includes(`keyframe: "${spec.keyframe}"`), `${spec.key} keyframe matches`);
		assert.ok(
			src.includes(`defaultDurationMs: ${spec.durationMs}`),
			`${spec.key} duration matches (${spec.durationMs})`,
		);
		assert.ok(
			src.includes(`defaultStaggerMs: ${spec.staggerMs}`),
			`${spec.key} stagger matches (${spec.staggerMs})`,
		);
	}
});

test("panel catalog mirrors GENIE_DURATIONS and GENIE_EASINGS", () => {
	const src = readFileSync(GENIE_SRC, "utf8");
	assert.ok(src.includes("hide: 420"));
	assert.ok(src.includes("show: 380"));
	assert.ok(src.includes('hide: "cubic-bezier(0.32, 0.72, 0, 1)"'));
	assert.ok(src.includes('show: "cubic-bezier(0.16, 1, 0.3, 1)"'));

	assert.deepEqual(getPanelAnimation("genie.hide")?.easing, {
		kind: "bezier",
		points: [0.32, 0.72, 0, 1],
	});
	assert.equal(getPanelAnimation("genie.show")?.durationMs, 380);
	assert.equal(PANEL_ANIMATIONS.length, 2);
});

test("caption keys cover the full AnimationEntry union", () => {
	const src = readFileSync(CAPTION_TYPES_SRC, "utf8");
	for (const key of CAPTION_ENTRY_KEYS) {
		assert.ok(src.includes(`"${key}"`), `caption entry ${key} exists in the type union`);
	}
});

test("legacy caption alias renames only the name, never the timing", () => {
	assert.equal(resolveCaptionEntry("slide-up"), "slideUp");
	assert.equal(resolveCaptionEntry("typewriter-effect"), "typeIn");
	assert.equal(resolveCaptionEntry("alreadyCanonical"), "alreadyCanonical");

	const legacy = {
		domain: "caption" as const,
		entry: "slide-up",
		durationMs: 160,
		perWordStaggerMs: 70,
	};
	const resolved = resolveCaptionSpec(legacy);
	assert.equal(resolved.spec.entry, "slideUp");
	assert.equal(resolved.spec.durationMs, 160, "legacy duration must survive");
	assert.equal(resolved.spec.perWordStaggerMs, 70, "legacy stagger must survive");
	assert.deepEqual(resolved.preserved, ["durationMs", "perWordStaggerMs"]);
});

test("alias must not inherit the catalog default duration", () => {
	const legacy = { domain: "caption" as const, entry: "slide-up", durationMs: 160 };
	const resolved = resolveCaptionSpec(legacy);
	assert.equal(resolved.spec.durationMs, 160);
	assert.notEqual(resolved.spec.durationMs, getClipAnimation("slideUp")?.durationMs);
});
