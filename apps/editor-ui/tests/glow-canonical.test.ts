/**
 * TXT-017 — D3 canonical glow by rendering domain + scale-aware tiles.
 *
 * Canonical formulas (mirror Rust GlowIR emission, builder.rs):
 *   caption: r = min(blur,14)*intensity + spread, passes r and r*0.4
 *   plain:   r = blur*intensity + spread,         passes r and r*0.5
 * Fixtures from TXT-014: F-G1 blur30/int2/spread6/op0.7 (34/13.6 caption,
 * 66/33 plain), F-G2 blur8/int1/spread0/op1 (8/3.2 caption, 8/4 plain).
 * Tile rule: shadow lengths scale by tileFont/clipFont (13/80 at fontSize
 * 80), preserving glow-to-glyph proportion instead of painting clip-space
 * radii at tile size (TXT-014: 66px blur on 13px text paints nothing).
 *
 * RUN: node --import tsx --test tests/glow-canonical.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { calculateTextStyles } from "../src/features/editor/player/styles";
import { buildAnimPreviewTextStyle } from "../src/features/editor/panels/utils/animation-preview-style";

const FG1 = { color: "#FF0000", blur: 30, intensity: 2, spread: 6, opacity: 0.7, enabled: true };
const FG2 = { color: "#FF0000", blur: 8, intensity: 1, spread: 0, opacity: 1, enabled: true };

function radii(style: any): number[] {
	// Shadow entries are "Xpx Ypx BLURpx COLOR" joined by ", " — the blur
	// radius is every third px length. (drop-shadow() uses the same shape.)
	const s: string | undefined = style?.textShadow ?? style?.filter;
	if (!s) return [];
	const lens = [...s.matchAll(/(-?\d+(?:\.\d+)?)px/g)].map((m) => parseFloat(m[1]));
	return lens.filter((_, i) => i % 3 === 2);
}
function approx(actual: number[], expected: number[], eps = 1e-6) {
	assert.equal(actual.length, expected.length, `radii ${JSON.stringify(actual)} vs ${JSON.stringify(expected)}`);
	actual.forEach((v, i) => assert.ok(Math.abs(v - expected[i]) <= eps, `radii[${i}] ${v} != ${expected[i]}`));
}
const glowDetails = (layers: any[], extra: any = {}) => ({
	fontSize: 80,
	effects: { glow: { enabled: true, layers } },
	...extra,
});

test("caption domain (wordBehavior): F-G1 clamp14 x0.4, F-G2 8/3.2", () => {
	const cap = { wordBehavior: { mode: "plain" } };
	approx(radii(calculateTextStyles(glowDetails([FG1], cap) as any)), [34, 13.6]);
	approx(radii(calculateTextStyles(glowDetails([FG2], cap) as any)), [8, 3.2]);
});

test("caption domain via explicit hint without wordBehavior (factory captions)", () => {
	approx(radii(calculateTextStyles(glowDetails([FG1]) as any, true)), [34, 13.6]);
	approx(radii(calculateTextStyles(glowDetails([FG2]) as any, true)), [8, 3.2]);
});

test("plain domain (no hint, no wordBehavior): unclamped x0.5", () => {
	approx(radii(calculateTextStyles(glowDetails([FG1]) as any)), [66, 33]);
	approx(radii(calculateTextStyles(glowDetails([FG2]) as any)), [8, 4]);
	approx(radii(calculateTextStyles(glowDetails([FG1]) as any, false)), [66, 33]);
});

test("legacy single glow: caption clamp+intensity+spread, plain raw blur", () => {
	const legacy = { glow: { enabled: true, color: "#FF0000", blur: 30, intensity: 2, spread: 6, opacity: 0.7 } };
	approx(radii(calculateTextStyles({ ...legacy, wordBehavior: { mode: "plain" } } as any)), [34]);
	approx(radii(calculateTextStyles(legacy as any)), [30]);
});

test("per-layer enabled:false excluded in both domains (TXT-013 semantics preserved)", () => {
	const layers = [{ ...FG1, enabled: false }, { ...FG2 }];
	approx(radii(calculateTextStyles(glowDetails(layers, { wordBehavior: { mode: "plain" } }) as any)), [8, 3.2]);
	approx(radii(calculateTextStyles(glowDetails(layers) as any)), [8, 4]);
});

test("kind disabled emits no glow shadows", () => {
	const style: any = calculateTextStyles({
		fontSize: 80,
		effects: { glow: { enabled: false, layers: [FG1] } },
	} as any);
	assert.equal(style.textShadow, undefined);
});

test("tile scaling: radii scale by tileFont/clipFont (13/80), appearance preserved", () => {
	const capTile: any = buildAnimPreviewTextStyle(glowDetails([FG1], { wordBehavior: { mode: "plain" } }), true);
	assert.equal(capTile.fontSize, 13);
	approx(radii(capTile), [34 * (13 / 80), 13.6 * (13 / 80)], 0.011);

	const plainTile: any = buildAnimPreviewTextStyle(glowDetails([FG1]), false);
	approx(radii(plainTile), [66 * (13 / 80), 33 * (13 / 80)], 0.011);

	const fg2Tile: any = buildAnimPreviewTextStyle(glowDetails([FG2], { wordBehavior: { mode: "plain" } }), true);
	approx(radii(fg2Tile), [8 * (13 / 80), 3.2 * (13 / 80)], 0.011);
});
