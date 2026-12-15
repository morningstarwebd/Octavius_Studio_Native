/**
 * TXT-002 — canonical writer consolidation.
 *
 * The horizontal-bar text/caption editors (basic-text / basic-caption) and
 * the caption preset pipeline must write the canonical structures only:
 * box* background, effects.{stroke,shadow}.layers, animations{}.
 * Legacy keys may appear in a patch ONLY as neutralisers
 * (transparent / 0 / undefined) that retire the stale carrier.
 * Readers must still surface legacy-stored values for old projects.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	textBackgroundPatch,
	textStrokePatch,
	textShadowPatch,
	clipToTextProperties,
} from "../src/features/editor/control-item/clip-compat";
import { buildTemplateDetailsPatch } from "../src/features/editor/data/caption-template-apply";
import { resolveCaptionEntry } from "../src/lib/animation/alias";

function fakeClip(details: Record<string, unknown>): any {
	return {
		id: "clip-1",
		type: "text",
		name: "T",
		details,
		display: { from: 0, to: 1000 },
		trim: { from: 0, to: 1000 },
		transform: { opacity: 1 },
	};
}

test("background patch writes canonical box keys and neutralises legacy", () => {
	const patch = textBackgroundPatch({}, "#112233");
	assert.equal(patch.boxBackgroundEnabled, true);
	assert.equal(patch.boxColor, "#112233");
	assert.equal(patch.backgroundColor, "transparent");
	// TXT-007: unset boxOpacity defaults to 0.8 (panel/Rust/preview default).
	assert.equal(patch.boxOpacity, 0.8);

	const off = textBackgroundPatch({ boxOpacity: 0.5 }, "transparent");
	assert.equal(off.boxBackgroundEnabled, false);
	assert.equal(off.boxColor, "transparent");
	assert.equal(off.boxOpacity, 0.5);
});

test("stroke patch writes effects.stroke layer, preserves other effects and legacy shadow", () => {
	const d = {
		borderWidth: 3,
		borderColor: "#ff0000",
		boxShadow: { color: "#000000", x: 2, y: 3, blur: 4 },
		effects: { glow: { enabled: true, layers: [{ color: "#00f", blur: 9, opacity: 0.7 }] } },
	};
	const patch: any = textStrokePatch(d, { width: 5 });
	assert.deepEqual(patch.effects.stroke, {
		enabled: true,
		layers: [{ color: "#ff0000", width: 5, opacity: 1 }],
	});
	// Untouched glow kind preserved.
	assert.equal(patch.effects.glow.enabled, true);
	// Legacy-only shadow converted up, not lost.
	assert.deepEqual(patch.effects.shadow.layers, [
		{ x: 2, y: 3, blur: 4, color: "#000000", opacity: 1 },
	]);
	assert.equal(patch.borderWidth, 0);
	assert.equal(patch.borderColor, "transparent");
});

test("stroke patch preserves canonical color when only width changes, and vice versa", () => {
	const d = {
		effects: {
			stroke: { enabled: true, layers: [{ color: "#123456", width: 2, opacity: 0.8 }] },
		},
	};
	const byWidth: any = textStrokePatch(d, { width: 7 });
	assert.equal(byWidth.effects.stroke.layers[0].color, "#123456");
	assert.equal(byWidth.effects.stroke.layers[0].opacity, 0.8);
	const byColor: any = textStrokePatch(d, { color: "#abcdef" });
	assert.equal(byColor.effects.stroke.layers[0].width, 2);
	const off: any = textStrokePatch(d, { width: 0 });
	// TXT-019 (N1): disabling the kind retains pre-existing layers (width
	// zeroed on layers[0]) instead of deleting them — approved semantics
	// change; see tests/clip-compat-layers.test.ts.
	assert.deepEqual(off.effects.stroke, {
		enabled: false,
		layers: [{ color: "#123456", width: 0, opacity: 0.8 }],
	});
});

test("shadow patch writes effects.shadow layer, preserves canonical stroke, neutralises boxShadow", () => {
	const d = {
		effects: {
			stroke: { enabled: true, layers: [{ color: "#111111", width: 4, opacity: 1 }] },
			shadow: { enabled: true, layers: [{ x: 1, y: 1, blur: 1, color: "#000", opacity: 0.6 }] },
		},
	};
	const patch: any = textShadowPatch(d, { color: "#222222", x: 5, y: 6, blur: 7 });
	assert.deepEqual(patch.effects.shadow.layers, [
		{ x: 5, y: 6, blur: 7, color: "#222222", opacity: 0.6 },
	]);
	assert.equal(patch.effects.stroke.enabled, true);
	assert.equal(patch.boxShadow, undefined);
	const off: any = textShadowPatch(d, { color: "#000000", x: 0, y: 0, blur: 0 });
	// TXT-019 (N1): kind disabled, layer retained (zeroed) — see above.
	assert.deepEqual(off.effects.shadow, {
		enabled: false,
		layers: [{ x: 0, y: 0, blur: 0, color: "#000000", opacity: 0.6 }],
	});
});

test("readers surface canonical values first and legacy values for old clips", () => {
	const canonical = clipToTextProperties(
		fakeClip({
			boxBackgroundEnabled: true,
			boxColor: "#445566",
			backgroundColor: "transparent",
			effects: {
				stroke: { enabled: true, layers: [{ color: "#102030", width: 6, opacity: 1 }] },
				shadow: { enabled: true, layers: [{ x: 8, y: 9, blur: 10, color: "#405060", opacity: 1 }] },
			},
			borderWidth: 99,
			borderColor: "#999999",
			boxShadow: { color: "#999999", x: 99, y: 99, blur: 99 },
		}) as any,
		"Inter",
	);
	assert.equal(canonical.backgroundColor, "#445566");
	assert.equal(canonical.borderWidth, 6);
	assert.equal(canonical.borderColor, "#102030");
	assert.deepEqual(canonical.boxShadow, { color: "#405060", x: 8, y: 9, blur: 10 });

	const legacy = clipToTextProperties(
		fakeClip({
			backgroundColor: "#778899",
			borderWidth: 3,
			borderColor: "#aabbcc",
			boxShadow: { color: "#ddeeff", x: 1, y: 2, blur: 3 },
		}) as any,
		"Inter",
	);
	assert.equal(legacy.backgroundColor, "#778899");
	assert.equal(legacy.borderWidth, 3);
	assert.equal(legacy.borderColor, "#aabbcc");
	assert.deepEqual(legacy.boxShadow, { color: "#ddeeff", x: 1, y: 2, blur: 3 });
});

test("template patch writes canonical animations, never legacy flat animation", () => {
	const template: any = {
		id: "t1",
		name: "T",
		category: "bold",
		typography: { fontFamily: "Inter", fontSize: 80 },
		colors: { text: "#ffffff" },
		animation: { entry: "fadeIn", durationMs: 300, perWordStaggerMs: 50 },
	};
	const patch: any = buildTemplateDetailsPatch(template);
	assert.deepEqual(patch.animations, { in: { name: "fadeIn" }, out: null, loop: null });
	assert.equal(patch.animDurationMs, 300);
	assert.equal("animation" in patch, false);
	assert.equal("animationDuration" in patch, false);

	const none: any = buildTemplateDetailsPatch({
		...template,
		animation: { entry: "none" },
	});
	assert.deepEqual(none.animations, { in: null, out: null, loop: null });
	assert.equal(none.animDurationMs, 200);
});

test("legacy caption-words animation keys resolve to gallery entry names", () => {
	assert.equal(resolveCaptionEntry("fade-in-full"), "fadeIn");
	assert.equal(resolveCaptionEntry("scale-up-0"), "scalePop");
	assert.equal(resolveCaptionEntry("translate-x"), "slideLeft");
	assert.equal(resolveCaptionEntry("scale-up-08"), "zoomIn");
	assert.equal(resolveCaptionEntry("scale-down-12"), "popUp");
	assert.equal(resolveCaptionEntry("jump"), "bounce");
	assert.equal(resolveCaptionEntry("pulse"), "pulseGlow");
});

test("multi-layer effects survive canonical patches (all layers preserved)", () => {
	const d = {
		effects: {
			glow: {
				enabled: true,
				layers: [
					{ color: "#ff0000", blur: 4, opacity: 1 },
					{ color: "#ff8800", blur: 18, opacity: 0.5 },
				],
			},
			shadow: {
				enabled: true,
				layers: [
					{ x: 1, y: 2, blur: 3, color: "#000000", opacity: 1 },
					{ x: 4, y: 5, blur: 6, color: "#111111", opacity: 0.7 },
				],
			},
			stroke: { enabled: true, layers: [{ color: "#222222", width: 3, opacity: 1 }] },
		},
	};
	const patch: any = textStrokePatch(d, { width: 9 });
	assert.equal(patch.effects.glow.layers.length, 2);
	assert.equal(patch.effects.shadow.layers.length, 2);
	assert.equal(patch.effects.stroke.layers[0].width, 9);
});
