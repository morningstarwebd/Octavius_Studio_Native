/**
 * Tests for the per-word effect helpers in
 * src/features/editor/panels/utils/per-word-effects.ts.
 *
 * These helpers bridge the three historical per-word effect shapes:
 *   A) { enabled, layers: [...] }
 *   B) [ { enabled, ... }, ... ]
 *   C) { enabled, ... }  (single legacy layer object)
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	normalizeEffectLayers,
	resolvePerWordEffect,
	applyEffectMaster,
	mergeEffects,
} from "../src/features/editor/panels/utils/per-word-effects";

// ---------------------------------------------------------------- normalize

test("normalizeEffectLayers: array passes through unchanged", () => {
	const layers = [{ enabled: true }, { enabled: false }];
	assert.equal(normalizeEffectLayers(layers), layers);
});

test("normalizeEffectLayers: { enabled, layers } resolves to inner layers", () => {
	const inner = [{ enabled: true }, { enabled: true }];
	const val = { enabled: true, layers: inner };
	assert.deepEqual(normalizeEffectLayers(val), inner);
});

test("normalizeEffectLayers: legacy single-layer object becomes a one-element array", () => {
	const layer = { enabled: true, x: 2, y: 2, blur: 4, color: "#000000" };
	assert.deepEqual(normalizeEffectLayers(layer), [layer]);
});

test("normalizeEffectLayers: undefined becomes an empty array", () => {
	assert.deepEqual(normalizeEffectLayers(undefined), []);
});

test("normalizeEffectLayers: null becomes an empty array", () => {
	assert.deepEqual(normalizeEffectLayers(null), []);
});

// ---------------------------------------------------------------- resolve

test("resolvePerWordEffect: missing index returns undefined", () => {
	const map: Record<number, unknown> = {};
	assert.equal(resolvePerWordEffect(map, 0), undefined);
});

test("resolvePerWordEffect: undefined map returns undefined", () => {
	assert.equal(resolvePerWordEffect(undefined, 0), undefined);
});

test("resolvePerWordEffect: array input produces normalized layers", () => {
	const layers = [{ enabled: true, x: 2 }, { enabled: true, y: 3 }];
	const res = resolvePerWordEffect({ 0: layers }, 0);
	assert.deepEqual(res, { enabled: true, layers });
});

test("resolvePerWordEffect: object wrapper input produces inner layers", () => {
	const inner = [{ enabled: true, blur: 4 }];
	const res = resolvePerWordEffect({ 0: { enabled: true, layers: inner } }, 0);
	assert.deepEqual(res, { enabled: true, layers: inner });
});

test("resolvePerWordEffect: legacy object input produces a one-element layer array", () => {
	const layer = { enabled: true, color: "#ffffff" };
	const res = resolvePerWordEffect({ 0: layer }, 0);
	assert.deepEqual(res, { enabled: true, layers: [layer] });
});

test("resolvePerWordEffect: enabled when at least one layer is enabled", () => {
	const res = resolvePerWordEffect(
		{ 0: [{ enabled: false }, { enabled: true }] },
		0,
	);
	assert.equal(res?.enabled, true);
});

test("resolvePerWordEffect: disabled when every layer has enabled false", () => {
	const res = resolvePerWordEffect(
		{ 0: [{ enabled: false }, { enabled: false }] },
		0,
	);
	assert.equal(res?.enabled, false);
});

test("resolvePerWordEffect: empty layers are disabled", () => {
	const res = resolvePerWordEffect({ 0: [] }, 0);
	assert.equal(res?.enabled, false);
	assert.deepEqual(res?.layers, []);
});

// ---------------------------------------------------------------- master

test("applyEffectMaster: true preserves layers", () => {
	const layers = [{ enabled: true, x: 2 }];
	const out = applyEffectMaster(layers, true);
	assert.deepEqual(out, layers);
});

test("applyEffectMaster: false sets every layer enabled to false", () => {
	const layers = [{ enabled: true, x: 2 }, { enabled: true }];
	const out = applyEffectMaster(layers, false);
	assert.deepEqual(out, [
		{ enabled: false, x: 2 },
		{ enabled: false },
	]);
});

test("applyEffectMaster: does not mutate the original layer array", () => {
	const layers = [{ enabled: true, x: 2 }];
	applyEffectMaster(layers, false);
	assert.deepEqual(layers, [{ enabled: true, x: 2 }]);
});

// ---------------------------------------------------------------- merge

test("mergeEffects: retains keys from current not present in patch", () => {
	const current = {
		shadow: { enabled: true, layers: [] },
		glow: { enabled: false, layers: [] },
		unrelated: 123,
	};
	const patch = {
		shadow: { enabled: false, layers: [{ enabled: true }] },
	};
	const merged = mergeEffects(current, patch);
	assert.deepEqual(merged.glow, current.glow);
	assert.equal(merged.unrelated, 123);
	assert.deepEqual(merged.shadow, patch.shadow);
});

test("mergeEffects: patch keys win over current", () => {
	const merged = mergeEffects(
		{ shadow: { enabled: true, layers: [] } },
		{ shadow: { enabled: false, layers: [{ enabled: true }] } },
	);
	assert.equal(merged.shadow.enabled, false);
});

test("mergeEffects: handles undefined current and patch", () => {
	assert.deepEqual(mergeEffects(undefined, { glow: {} }), { glow: {} });
	assert.deepEqual(mergeEffects({ shadow: {} }, undefined), { shadow: {} });
});
