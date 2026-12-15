/**
 * TXT-019 — N1: horizontal-bar stroke/shadow patches must preserve every
 * effect layer. Red-first suite (authored before the fix): edit fixtures
 * carry 3 layers (incl. a disabled layer and an extra-field layer); the
 * bar patch edits layers[0] (displayed layer) and must retain the rest
 * verbatim. Legacy-conversion and shorthand shapes pin pre-fix behaviour
 * that TXT-019 must NOT change (N4 shorthand stays out of scope).
 *
 * RUN: node --import tsx --test tests/clip-compat-layers.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	textStrokePatch,
	textShadowPatch,
} from "../src/features/editor/control-item/clip-compat";

const strokeLayers = () => [
	{ color: "#111111", width: 2, opacity: 0.9 },
	{ color: "#222222", width: 5, opacity: 0.5, enabled: true, custom: "keep-me" },
	{ color: "#333333", width: 9, opacity: 0.25, enabled: false },
];
const shadowLayers = () => [
	{ x: 1, y: 2, blur: 3, color: "#444444", opacity: 0.8 },
	{ x: -4, y: 5, blur: 6, color: "#555555", opacity: 0.4, enabled: true },
	{ x: 7, y: -8, blur: 9, color: "#666666", opacity: 0.2, enabled: false },
];
const strokeDetails = () => ({
	effects: {
		stroke: { enabled: true, layers: strokeLayers() },
		glow: { enabled: true, layers: [{ color: "#00f", blur: 9, opacity: 0.7 }] },
	},
});
const shadowDetails = () => ({
	effects: {
		shadow: { enabled: true, layers: shadowLayers() },
		stroke: { enabled: true, layers: [{ color: "#111111", width: 4, opacity: 1 }] },
	},
});

test("stroke width edit: layers[0] updated, layers[1..] preserved verbatim", () => {
	const patch: any = textStrokePatch(strokeDetails() as any, { width: 7 });
	assert.equal(patch.effects.stroke.enabled, true);
	assert.equal(patch.effects.stroke.layers.length, 3);
	assert.deepEqual(patch.effects.stroke.layers[0], { color: "#111111", width: 7, opacity: 0.9 });
	assert.deepEqual(patch.effects.stroke.layers[1], strokeLayers()[1]);
	assert.deepEqual(patch.effects.stroke.layers[2], strokeLayers()[2]);
	// Other kind untouched; legacy neutralisers retained.
	assert.deepEqual(patch.effects.glow, strokeDetails().effects.glow);
	assert.equal(patch.borderWidth, 0);
	assert.equal(patch.borderColor, "transparent");
});

test("stroke color edit: only layers[0].color changes", () => {
	const patch: any = textStrokePatch(strokeDetails() as any, { color: "#abcdef" });
	assert.equal(patch.effects.stroke.layers.length, 3);
	assert.deepEqual(patch.effects.stroke.layers[0], { color: "#abcdef", width: 2, opacity: 0.9 });
	assert.deepEqual(patch.effects.stroke.layers[1], strokeLayers()[1]);
	assert.deepEqual(patch.effects.stroke.layers[2], strokeLayers()[2]);
});

test("shadow edit: layers[0] updated, layers[1..] preserved verbatim", () => {
	const patch: any = textShadowPatch(shadowDetails() as any, { color: "#999999", x: 10, y: 11, blur: 12 });
	assert.equal(patch.effects.shadow.enabled, true);
	assert.equal(patch.effects.shadow.layers.length, 3);
	assert.deepEqual(patch.effects.shadow.layers[0], { x: 10, y: 11, blur: 12, color: "#999999", opacity: 0.8 });
	assert.deepEqual(patch.effects.shadow.layers[1], shadowLayers()[1]);
	assert.deepEqual(patch.effects.shadow.layers[2], shadowLayers()[2]);
	assert.equal(patch.boxShadow, undefined);
});

test("disabled first layer: patch edits first ELIGIBLE layer (TXT-032D D3), disabled untouched", () => {
	const layers = strokeLayers();
	layers[0] = { ...layers[0], enabled: false } as any;
	const d: any = { effects: { stroke: { enabled: true, layers } } };
	const patch: any = textStrokePatch(d, { width: 6 });
	assert.equal(patch.effects.stroke.layers.length, 3);
	// D3: displayed layer = first eligible (index 1); disabled layer preserved verbatim.
	assert.deepEqual(patch.effects.stroke.layers[0], { ...strokeLayers()[0], enabled: false });
	assert.deepEqual(patch.effects.stroke.layers[1], { ...strokeLayers()[1], width: 6 });
	assert.deepEqual(patch.effects.stroke.layers[2], strokeLayers()[2]);
});

test("stroke width 0: kind disabled but pre-existing layers retained", () => {
	const patch: any = textStrokePatch(strokeDetails() as any, { width: 0 });
	assert.equal(patch.effects.stroke.enabled, false);
	assert.equal(patch.effects.stroke.layers.length, 3);
	assert.deepEqual(patch.effects.stroke.layers[0], { color: "#111111", width: 0, opacity: 0.9 });
	assert.deepEqual(patch.effects.stroke.layers[1], strokeLayers()[1]);
	assert.deepEqual(patch.effects.stroke.layers[2], strokeLayers()[2]);
});

test("shadow zeroed: kind disabled but pre-existing layers retained", () => {
	const patch: any = textShadowPatch(shadowDetails() as any, { color: "#000000", x: 0, y: 0, blur: 0 });
	assert.equal(patch.effects.shadow.enabled, false);
	assert.equal(patch.effects.shadow.layers.length, 3);
	assert.deepEqual(patch.effects.shadow.layers[0], { x: 0, y: 0, blur: 0, color: "#000000", opacity: 0.8 });
	assert.deepEqual(patch.effects.shadow.layers[1], shadowLayers()[1]);
	assert.deepEqual(patch.effects.shadow.layers[2], shadowLayers()[2]);
});

test("legacy stroke conversion unchanged (no effects kind present)", () => {
	const patch: any = textStrokePatch({ borderWidth: 3, borderColor: "#ff0000" } as any, { width: 5 });
	assert.deepEqual(patch.effects.stroke, {
		enabled: true,
		layers: [{ color: "#ff0000", width: 5, opacity: 1 }],
	});
	assert.equal(patch.borderWidth, 0);
	const off: any = textStrokePatch({ borderWidth: 3, borderColor: "#ff0000" } as any, { width: 0 });
	assert.equal(off.effects.stroke.enabled, false);
});

test("legacy shadow conversion unchanged (boxShadow carrier)", () => {
	const patch: any = textShadowPatch(
		{ boxShadow: { color: "#000000", x: 2, y: 3, blur: 4 } } as any,
		{ color: "#222222", x: 5, y: 6, blur: 7 },
	);
	assert.deepEqual(patch.effects.shadow, {
		enabled: true,
		layers: [{ x: 5, y: 6, blur: 7, color: "#222222", opacity: 1 }],
	});
	assert.equal(patch.boxShadow, undefined);
});

test("shorthand effects shape behaviour unchanged (N4 out of scope)", () => {
	// Pre-fix: fx object without layers array reads as width 0 / #000000,
	// patch synthesizes one canonical layer. TXT-019 must not alter this.
	const d: any = { effects: { stroke: { width: 3, color: "#aabbcc" } } };
	const patch: any = textStrokePatch(d, { width: 7 });
	assert.deepEqual(patch.effects.stroke, {
		enabled: true,
		layers: [{ color: "#000000", width: 7, opacity: 1 }],
	});
});

test("patch purity: input details never mutated across repeated patches", () => {
	const d: any = strokeDetails();
	const before = JSON.parse(JSON.stringify(d));
	textStrokePatch(d, { width: 7 });
	textStrokePatch(d, { color: "#abcdef" });
	textStrokePatch(d, { width: 0 });
	assert.deepEqual(d, before);

	const s: any = shadowDetails();
	const sBefore = JSON.parse(JSON.stringify(s));
	textShadowPatch(s, { color: "#999999", x: 10, y: 11, blur: 12 });
	textShadowPatch(s, { color: "#000000", x: 0, y: 0, blur: 0 });
	assert.deepEqual(s, sBefore);
});

test("persistence round-trip: edited details serialize/reload with layers intact", () => {
	const d: any = strokeDetails();
	const patch: any = textStrokePatch(d, { width: 7 });
	const merged = { ...d, ...patch };
	const reloaded = JSON.parse(JSON.stringify(merged));
	assert.equal(reloaded.effects.stroke.layers.length, 3);
	assert.deepEqual(reloaded.effects.stroke.layers, patch.effects.stroke.layers);
	assert.deepEqual(reloaded.effects.stroke.layers[1], strokeLayers()[1]);

	const sd: any = shadowDetails();
	const sPatch: any = textShadowPatch(sd, { color: "#999999", x: 10, y: 11, blur: 12 });
	const sReloaded = JSON.parse(JSON.stringify({ ...sd, ...sPatch }));
	assert.equal(sReloaded.effects.shadow.layers.length, 3);
	assert.deepEqual(sReloaded.effects.shadow.layers, sPatch.effects.shadow.layers);
	assert.deepEqual(sReloaded.effects.shadow.layers[2], shadowLayers()[2]);
});
