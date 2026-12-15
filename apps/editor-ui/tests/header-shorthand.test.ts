/**
 * TXT-020 — N4: auto-caption header shorthand representation mismatch.
 *
 * Pre-fix writer (timeline/header.tsx:312-316):
 *   effects: { glow: {radius:18, color, intensity:1},
 *              stroke: {width:0.06, color}, blur: {amount:2} }
 * plus legacy borderWidth:2 / borderColor #000 on the clip.
 * Every live consumer (player resolver, dock, EffectsSection, Rust
 * read_effect_layers) reads only canonical {enabled, layers[]} — the
 * shorthand glow is invisible everywhere and the stroke shows only via
 * the legacy carrier. Part 1 pins that reader behaviour (characterization,
 * passes before and after TXT-020: readers are untouched). Part 2 is the
 * writer contract (RED before the fix: canonical module absent).
 *
 * RUN: node --import tsx --test tests/header-shorthand.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { calculateTextStyles } from "../src/features/editor/player/styles";

// Exact pre-fix header output shape (header.tsx:312-316 + 408-409).
const shorthandDetails = () => ({
	fontSize: 32,
	fontFamily: "Inter-Bold",
	color: "#FFFFFF",
	wordBehavior: {
		mode: "currentWord",
		activeWordColor: "#A0D83E",
		highlightBackground: "#A0D83E",
		inactiveWordOpacity: 0.4,
	},
	effects: {
		glow: { radius: 18, color: "#A0D83E", intensity: 1 },
		stroke: { width: 0.06, color: "#000000" },
		blur: { amount: 2 },
	},
	borderWidth: 2,
	borderColor: "#000000",
});

test("characterization: shorthand glow emits no glow in the player resolver (defect repro)", () => {
	const style: any = calculateTextStyles(shorthandDetails() as any, true);
	assert.equal(style.textShadow, undefined);
});

test("characterization: shorthand stroke invisible; legacy borderWidth 2 shows instead", () => {
	const style: any = calculateTextStyles(shorthandDetails() as any, true);
	assert.match(String(style.WebkitTextStroke), /^2px /);
});

test("writer contract: auto-caption fragment is canonical layered effects", async () => {
	const m: any = await import("../src/features/editor/captions/auto-caption-effects");
	assert.equal(typeof m.autoCaptionEffectsDetails, "function");
	const frag = m.autoCaptionEffectsDetails();
	assert.deepEqual(frag.effects, {
		glow: {
			enabled: true,
			layers: [{ color: "#A0D83E", blur: 18, intensity: 1, spread: 0, opacity: 1 }],
		},
		stroke: {
			enabled: true,
			// TXT-028 (D4 ruling): generation-time fraction conversion
			// 0.06 x 32 (header generation fontSize) = 1.92px canonical.
			layers: [{ color: "#000000", width: 1.92, opacity: 1 }],
		},
	});
	// Blur amount lands in the established scalar carrier (template-apply
	// convention), not an effects.blur kind no consumer reads.
	assert.equal(frag.blur, 2);
	assert.equal(frag.effects.blur, undefined);
	// Legacy stroke carrier neutralised (canonical-writer pattern).
	assert.equal(frag.borderWidth, 0);
	assert.equal(frag.borderColor, "transparent");
});

test("writer contract: fresh objects per call (no shared reference across captions)", async () => {
	const m: any = await import("../src/features/editor/captions/auto-caption-effects");
	const a = m.autoCaptionEffectsDetails();
	const b = m.autoCaptionEffectsDetails();
	assert.notEqual(a, b);
	assert.notEqual(a.effects, b.effects);
	assert.notEqual(a.effects.glow.layers, b.effects.glow.layers);
	assert.notEqual(a.effects.glow.layers[0], b.effects.glow.layers[0]);
});

test("preview evaluation: canonical fragment yields clamp-14 glow stack + authored stroke", async () => {
	const m: any = await import("../src/features/editor/captions/auto-caption-effects");
	const details: any = {
		fontSize: 32,
		fontFamily: "Inter-Bold",
		color: "#FFFFFF",
		wordBehavior: { mode: "currentWord" },
		...m.autoCaptionEffectsDetails(),
	};
	const style: any = calculateTextStyles(details, true);
	// Caption domain: min(18,14)*1+0 = 14, second pass x0.4 = 5.6.
	// (Numeric compare: 14*0.4 renders as 5.6000000000000005 in JS floats.)
	const radii = [...String(style.textShadow).matchAll(/(-?\d+(?:\.\d+)?)px/g)]
		.map((mm) => parseFloat(mm[1]))
		.filter((_, i) => i % 3 === 2);
	assert.equal(radii.length, 2);
	assert.ok(Math.abs(radii[0] - 14) < 1e-9, `first radius ${radii[0]}`);
	assert.ok(Math.abs(radii[1] - 5.6) < 1e-9, `second radius ${radii[1]}`);
	assert.match(String(style.textShadow), /160, 216, 62/);
	// TXT-028 (D4): stroke emitted as generation-time px (0.06 x 32 = 1.92).
	assert.match(String(style.WebkitTextStroke), /^1\.92px /);
});

test("persistence: fragment JSON round-trip intact", async () => {
	const m: any = await import("../src/features/editor/captions/auto-caption-effects");
	const frag = m.autoCaptionEffectsDetails();
	assert.deepEqual(JSON.parse(JSON.stringify(frag)), frag);
});
