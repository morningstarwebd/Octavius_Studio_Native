/**
 * kalakar-gfxm-template.test.ts — KP-001 "GFXM" recreation contract.
 *
 * docs/kalakar-preset-research/presets/KP-001-gfxm describes a Kalakar
 * caption preset: white Libre Bodoni lowercase base with a white glow, and
 * power words in huge Anton uppercase filled with a vertical
 * yellow→orange gradient. This test pins the native Octavius template
 * (`kalakar-gfxm`) and the details patch `buildTemplateDetailsPatch`
 * expands from it, so the recreation cannot silently drift.
 *
 * RUN: node --import tsx --test tests/kalakar-gfxm-template.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import { getTemplate, templates } from "../src/features/editor/data/caption-templates";
import { buildTemplateDetailsPatch } from "../src/features/editor/data/caption-template-apply";
import { FONT_DEFINITIONS } from "../src/features/editor/data/font-definitions";

const words = [
	{ word: "debug", start: 0, end: 400, is_power: false },
	{ word: "sessions", start: 400, end: 900, is_power: true },
	{ word: "drag", start: 900, end: 1300, is_power: true },
	{ word: "on", start: 1300, end: 1600, is_power: false },
] as never[] as Parameters<typeof buildTemplateDetailsPatch>[1];

test("kalakar-gfxm is registered as a creator template", () => {
	const t = getTemplate("ocx-cap-bodoni-radiance");
	assert.equal(t.id, "ocx-cap-bodoni-radiance");
	assert.equal(t.name, "Bodoni Radiance");
	assert.equal(t.category, "creator");
	assert.ok(templates.some((x) => x.id === "ocx-cap-bodoni-radiance"));
});

test("base typography matches KP-001 (Libre Bodoni lowercase white)", () => {
	const patch = buildTemplateDetailsPatch(getTemplate("ocx-cap-bodoni-radiance"), words) as Record<string, any>;
	assert.equal(patch.fontFamily, "Libre Bodoni");
	assert.equal(patch.fontWeight, 400);
	assert.equal(patch.fontSize, 105);
	assert.equal(patch.textTransform, "lowercase");
	assert.equal(patch.lineHeight, 1);
	assert.equal(patch.letterSpacing, "-8px");
	assert.equal(patch.color, "#FFFFFF");
	// TXT-002 canonical animation shape (was legacy animation/animationDuration).
	assert.deepEqual(patch.animations, { in: { name: "softFocus" }, out: null, loop: null });
	assert.equal(patch.animDurationMs, 400);
});

test("white glow layer is built from the template effect", () => {
	const patch = buildTemplateDetailsPatch(getTemplate("ocx-cap-bodoni-radiance"), words) as Record<string, any>;
	const glow = patch.effects.glow;
	assert.equal(glow.enabled, true);
	assert.equal(glow.layers.length, 1);
	assert.equal(glow.layers[0].color, "#FFFFFF");
	assert.equal(glow.layers[0].blur, 40);
	assert.equal(glow.layers[0].intensity, 2);
	// Source glow is 40px at 25% opacity; intensity scales radius only, so
	// the softness must come from the layer opacity.
	assert.equal(glow.layers[0].opacity, 0.25);
	assert.equal(patch.effects.shadow.enabled, false);
});

test("power words expand to Anton uppercase gradient overrides", () => {
	const patch = buildTemplateDetailsPatch(getTemplate("ocx-cap-bodoni-radiance"), words) as Record<string, any>;
	// Anton at 105 * 1.266 = 133px (source emphasis computed size 132.922px).
	assert.deepEqual(patch.wordFontFamilies, { "1": "Anton", "2": "Anton" });
	assert.deepEqual(patch.wordSizes, { "1": 133, "2": 133 });
	assert.deepEqual(patch.wordTextTransforms, { "1": "uppercase", "2": "uppercase" });

	const grad = patch.wordGradients["1"];
	assert.equal(grad.type, "linear");
	assert.equal(grad.angle, 180);
	assert.equal(grad.colorA, "#FFEC00");
	assert.equal(grad.colorB, "#C14000");
	assert.equal(grad.stops.length, 3);
	assert.deepEqual(grad.stops[0], { color: "#FFEC00", position: 0 });
	assert.deepEqual(grad.stops[1], { color: "#FF8400", position: 0.434 });
	assert.deepEqual(grad.stops[2], { color: "#C14000", position: 1 });
	assert.deepEqual(patch.wordGradients["2"], grad);
	// Non-power words carry no overrides.
	assert.equal(patch.wordGradients["0"], undefined);
	assert.equal("3" in patch.wordFontFamilies, false);
});

test("both preset fonts are registered in the font catalog", () => {
	const byName = new Map(FONT_DEFINITIONS.map((f: any) => [f.name, f]));
	const bodoni = byName.get("Libre Bodoni") as any;
	assert.ok(bodoni, "Libre Bodoni must be in FONT_DEFINITIONS");
	assert.equal(bodoni.source, "google");
	assert.match(bodoni.url, /librebodoni/);
	const anton = byName.get("Anton") as any;
	assert.ok(anton, "Anton must be in FONT_DEFINITIONS");
	assert.match(anton.url, /anton/);
});
