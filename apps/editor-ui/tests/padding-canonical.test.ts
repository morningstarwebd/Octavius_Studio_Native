/**
 * TXT-016 — D4 canonical padding (approved behaviour; supersedes TXT-015
 * characterization of the divergent pre-unification behaviour).
 *
 * Canonical quantity A chain (single source `boxPaddingX/Y`):
 *   X: boxPaddingX ?? containerPaddingX ?? padding ?? 16
 *   Y: boxPaddingY ?? containerPaddingY ?? 8
 * Explicit 0 is preserved; null/non-numeric counts as absent (never
 * coerced). Per-word quantity C resolves only from the word entry,
 * defaults (8, 4).
 *
 * RUN: node --import tsx --test tests/padding-canonical.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { calculateTextStyles } from "../src/features/editor/player/styles";
import { buildTemplateDetailsPatch } from "../src/features/editor/data/caption-template-apply";
import { resolvePerWordBoxPadding } from "../src/features/editor/render/shared/caption-box-style";

function baseTemplate(layout: any = {}): any {
	return {
		id: "pad-test",
		name: "Pad Test",
		category: "bold",
		typography: { fontFamily: "Inter", fontSize: 100, fontWeight: 700 },
		colors: { text: "#ffffff", background: "#000000" },
		effects: {},
		layout,
		animation: { entry: "fadeIn", durationMs: 250 },
	};
}

function boxPadding(details: any): string | undefined {
	const style: any = calculateTextStyles({
		boxBackgroundEnabled: true,
		boxColor: "#112233",
		boxStyle: "solid",
		...details,
	} as any);
	return style.padding;
}

test("apply builder writes canonical box padding only (no container duplication)", () => {
	const def: any = buildTemplateDetailsPatch(baseTemplate({}));
	assert.equal(def.containerPaddingX, undefined);
	assert.equal(def.containerPaddingY, undefined);
	assert.equal(def.boxPaddingX, 16);
	assert.equal(def.boxPaddingY, 8);
});

test("apply builder maps explicit template container padding into canonical box", () => {
	const explicit: any = buildTemplateDetailsPatch(
		baseTemplate({ containerPaddingX: 22, containerPaddingY: 12 }),
	);
	assert.equal(explicit.containerPaddingX, undefined);
	assert.equal(explicit.containerPaddingY, undefined);
	assert.equal(explicit.boxPaddingX, 22);
	assert.equal(explicit.boxPaddingY, 12);
});

test("resolver: applied shapes resolve box values", () => {
	assert.equal(boxPadding({ boxPaddingX: 16, boxPaddingY: 8 }), "8px 16px");
	assert.equal(boxPadding({ boxPaddingX: 22, boxPaddingY: 12 }), "12px 22px");
});

test("resolver: container-only legacy shape now resolves container values", () => {
	assert.equal(boxPadding({ containerPaddingX: 22, containerPaddingY: 12 }), "12px 22px");
});

test("resolver: scalar-only legacy shape resolves X from padding, Y default 8", () => {
	assert.equal(boxPadding({ padding: 24 }), "8px 24px");
});

test("resolver: neither shape defaults to 16/8", () => {
	assert.equal(boxPadding({}), "8px 16px");
});

test("resolver: explicit zero preserved on both axes (never treated as missing)", () => {
	assert.equal(boxPadding({ boxPaddingX: 0, boxPaddingY: 0 }), "0px 0px");
	// Zero container still wins over the 16 default when box keys are absent.
	assert.equal(boxPadding({ containerPaddingX: 0, containerPaddingY: 0 }), "0px 0px");
});

test("resolver: null counts as absent and falls through the chain", () => {
	assert.equal(
		boxPadding({
			boxPaddingX: null,
			containerPaddingX: 22,
			boxPaddingY: null,
			containerPaddingY: 12,
		}),
		"12px 22px",
	);
	assert.equal(boxPadding({ boxPaddingX: null, boxPaddingY: null }), "8px 16px");
});

test("resolver: malformed non-numeric values are absent, never coerced", () => {
	assert.equal(boxPadding({ boxPaddingX: "wide", boxPaddingY: {} }), "8px 16px");
	assert.equal(
		boxPadding({ boxPaddingX: "wide", padding: 24, boxPaddingY: "tall" }),
		"8px 24px",
	);
});

test("resolver: mixed canonical/legacy — box wins, container beats scalar", () => {
	assert.equal(
		boxPadding({ boxPaddingX: 20, containerPaddingX: 22, boxPaddingY: 9, containerPaddingY: 12 }),
		"9px 20px",
	);
	assert.equal(boxPadding({ padding: 24, containerPaddingX: 22 }), "8px 22px");
});

test("resolver: no box background emits no padding", () => {
	const style: any = calculateTextStyles({
		boxBackgroundEnabled: false,
		boxPaddingX: 20,
		boxPaddingY: 9,
	} as any);
	assert.equal(style.padding, undefined);
});

test("per-word resolver: own entry only, defaults (8,4), zero preserved, malformed absent", () => {
	assert.deepEqual(resolvePerWordBoxPadding(undefined), { padX: 8, padY: 4 });
	assert.deepEqual(resolvePerWordBoxPadding({}), { padX: 8, padY: 4 });
	assert.deepEqual(resolvePerWordBoxPadding({ boxPaddingX: 3, boxPaddingY: 2 }), { padX: 3, padY: 2 });
	assert.deepEqual(resolvePerWordBoxPadding({ boxPaddingX: 0 }), { padX: 0, padY: 4 });
	assert.deepEqual(resolvePerWordBoxPadding({ boxPaddingX: "wide", boxPaddingY: null }), { padX: 8, padY: 4 });
	// Clip-level keys on the same object never leak into quantity C beyond
	// the word entry's own boxPadding keys.
	assert.deepEqual(resolvePerWordBoxPadding({ containerPaddingX: 22, padding: 24 }), { padX: 8, padY: 4 });
});
