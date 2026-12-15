/**
 * TXT-004 — layered template schema + lossless apply.
 *
 * Templates may author effects as explicit layer stacks (the form the
 * Effects panel writes and the Rust renderer paints). The applier must
 * preserve every layer and every declared opacity, honour outline and
 * layout.boxOpacity/maxWidth, and keep the legacy single-object expansion
 * byte-stable for existing templates.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { buildTemplateDetailsPatch } from "../src/features/editor/data/caption-template-apply";

function baseTemplate(effects: any = {}, layout: any = {}): any {
	return {
		id: "layer-test",
		name: "Layer Test",
		category: "bold",
		typography: { fontFamily: "Inter", fontSize: 100, fontWeight: 700 },
		colors: { text: "#ffffff", background: "#000000" },
		effects,
		layout,
		animation: { entry: "fadeIn", durationMs: 250 },
	};
}

test("layered glow/shadow/stroke/outline are preserved verbatim with opacities", () => {
	const patch: any = buildTemplateDetailsPatch(
		baseTemplate({
			glow: {
				radius: 1,
				color: "#000000",
				layers: [
					{ color: "#ff0000", blur: 6, intensity: 1.2, opacity: 0.9, spread: 1 },
					{ color: "#ff8800", radius: 24, opacity: 0.35 },
				],
			},
			shadow: {
				x: 0,
				y: 0,
				color: "#000000",
				layers: [
					{ x: 2, y: 3, blur: 4, color: "#111111", opacity: 0.8 },
					{ x: 5, y: 6, blur: 7, color: "#222222" },
				],
			},
			stroke: {
				width: 9,
				color: "#000000",
				layers: [
					{ width: 2, color: "#333333", opacity: 0.7 },
					{ width: 0.05, color: "#444444" },
				],
			},
			outline: {
				width: 4,
				color: "#555555",
				opacity: 0.6,
				layers: [{ width: 3, color: "#666666", opacity: 0.5 }],
			},
		}),
	);
	assert.equal(patch.effects.glow.layers.length, 2);
	assert.deepEqual(patch.effects.glow.layers[0], {
		color: "#ff0000",
		blur: 6,
		intensity: 1.2,
		spread: 1,
		opacity: 0.9,
		enabled: true,
	});
	assert.equal(patch.effects.glow.layers[1].blur, 24);
	assert.equal(patch.effects.glow.layers[1].opacity, 0.35);
	assert.equal(patch.effects.shadow.layers.length, 2);
	assert.equal(patch.effects.shadow.layers[0].opacity, 0.8);
	assert.equal(patch.effects.shadow.layers[1].opacity, 1);
	assert.equal(patch.effects.stroke.layers.length, 2);
	assert.equal(patch.effects.stroke.layers[0].opacity, 0.7);
	// Fractional layer width scales by font size, like the shorthand rule.
	assert.equal(patch.effects.stroke.layers[1].width, 5);
	assert.deepEqual(patch.effects.outline, {
		enabled: true,
		layers: [{ color: "#666666", width: 3, opacity: 0.5, enabled: true }],
	});
});

test("single-object shorthand honours declared opacities (was forced to 1)", () => {
	const patch: any = buildTemplateDetailsPatch(
		baseTemplate({
			shadow: { x: 1, y: 2, blur: 3, color: "#111111", opacity: 0.4 },
			stroke: { width: 3, color: "#222222", opacity: 0.6 },
			outline: { width: 2, color: "#333333", opacity: 0.5 },
		}),
	);
	assert.equal(patch.effects.shadow.layers[0].opacity, 0.4);
	assert.equal(patch.effects.stroke.layers[0].opacity, 0.6);
	assert.deepEqual(patch.effects.outline.layers[0], {
		color: "#333333",
		width: 2,
		opacity: 0.5,
		enabled: true,
	});
});

test("absent outline stays disabled; absent effects stay disabled", () => {
	const patch: any = buildTemplateDetailsPatch(baseTemplate());
	assert.deepEqual(patch.effects.outline, { enabled: false, layers: [] });
	assert.deepEqual(patch.effects.glow, { enabled: false, layers: [] });
	assert.deepEqual(patch.effects.shadow, { enabled: false, layers: [] });
	assert.deepEqual(patch.effects.stroke, { enabled: false, layers: [] });
});

test("layout.boxOpacity honoured with 0.8 default; maxWidth applied only when declared", () => {
	const withLayout: any = buildTemplateDetailsPatch(
		baseTemplate({}, { boxOpacity: 0.55, maxWidth: "80%" }),
	);
	assert.equal(withLayout.boxOpacity, 0.55);
	assert.equal(withLayout.maxWidth, "80%");

	const plain: any = buildTemplateDetailsPatch(baseTemplate());
	assert.equal(plain.boxOpacity, 0.8);
	assert.equal("maxWidth" in plain, false);
});

test("legacy single-object templates expand exactly as before (one layer, defaults)", () => {
	const patch: any = buildTemplateDetailsPatch(
		baseTemplate({
			glow: { radius: 22, color: "#C8FF00", intensity: 1.2 },
			shadow: { x: 2, y: 4, blur: 6, color: "#000000" },
			stroke: { width: 0.04, color: "#ffffff" },
		}),
	);
	assert.deepEqual(patch.effects.glow.layers, [
		{
			color: "#C8FF00",
			blur: 22,
			intensity: 1.2,
			spread: 0,
			opacity: 1,
			enabled: true,
		},
	]);
	assert.equal(patch.effects.shadow.layers[0].opacity, 1);
	assert.equal(patch.effects.stroke.layers[0].width, 4);
});
