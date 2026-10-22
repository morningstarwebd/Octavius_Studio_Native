/**
 * tests/blur-standins.test.ts
 *
 * THE BLUR & SHARPEN BROWSER STAND-INS MUST BE DISTINCT AND NEVER NO-OPS.
 *
 * THE REGRESSION THIS PINS
 * -------------------------
 * Six of the ten Blur & Sharpen entries used to emit the IDENTICAL
 * `blur(Npx)` filter string, so the panel showed one effect repeated ten
 * times. Sharpen and Median emitted NOTHING at all, so those two rendered
 * as no-ops. Unsharp Mask emitted a bare `contrast()` - which is not an
 * unsharp mask.
 *
 * That is what "a few effects are not appropriate, mostly the blur
 * category" looked like from the panel: a row of effects that all looked
 * the same, or did not look like anything.
 *
 * The Rust renderer is the DEFINITION of these effects (the donor kernels
 * in `renderer/src/vendor/blur.rs`). `buildFilter` is the browser
 * approximation, so the contract is not "faithful" - CSS cannot express an
 * iris gather or a focus field - but:
 *
 *   1. every stand-in is DISTINCT from every other in the category;
 *   2. no stand-in is a NO-OP: with its controls at a meaningful value it
 *      produces a non-empty filter;
 *   3. a stand-in is allowed to be EMPTY only when every control is at its
 *      zero/off default (an effect at zero strength does nothing).
 *
 * RUN: node --import tsx --test tests/blur-standins.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	VIDEO_EFFECTS,
	getEffectsByCategory,
} from "../src/features/editor/data/video-effects";

/**
 * The catalogue appends " [Rust]" to donor-kernel effects, so the display
 * names carry that suffix. Match on the stem.
 */
function findByName(stem: string) {
	return VIDEO_EFFECTS.find((d) => d.name === stem || d.name === `${stem} [Rust]`);
}

/** The Blur & Sharpen entries, with their controls at a meaningful value. */
function blurEntriesWithLiveParams() {
	const category = getEffectsByCategory("blur-sharpen" as never);
	return category.map((def) => {
		const params: Record<string, number | string | boolean> = {};
		for (const control of def.controls) {
			// A middle-of-the-road value for every control type, so a
			// stand-in cannot pass by being empty at its zero default.
			if (control.type === "toggle") params[control.key] = true;
			else if (control.type === "select")
				params[control.key] = control.options?.[0]?.value ?? "";
			else if (control.type === "color") params[control.key] = "#808080";
			else params[control.key] = control.default;
			// Nudge range controls off their default so a stand-in that
			// ignores its controls still produces something.
			if (control.type === "range") {
				params[control.key] = Math.max(
					control.min,
					Math.min(control.max, control.default + control.step),
				);
			}
		}
		return { def, params, filter: def.buildFilter(params).filter ?? "" };
	});
}

test("no two Blur & Sharpen stand-ins produce the same filter", () => {
	const entries = blurEntriesWithLiveParams();
	const byFilter = new Map<string, string[]>();
	for (const { def, filter } of entries) {
		if (!filter) continue;
		const list = byFilter.get(filter) ?? [];
		list.push(def.name);
		byFilter.set(filter, list);
	}
	const duplicates = [...byFilter.entries()].filter(([, names]) => names.length > 1);
	assert.deepEqual(
		duplicates,
		[],
		`these Blur & Sharpen effects produce an IDENTICAL browser filter, so the ` +
			`panel reads as one effect repeated: ${duplicates
				.map(([f, names]) => `${names.join(" + ")} -> ${f}`)
				.join("; ")}`,
	);
});

test("every Blur & Sharpen stand-in does SOMETHING", () => {
	const entries = blurEntriesWithLiveParams();
	const silent = entries
		.filter(({ filter }) => filter.trim() === "")
		.map(({ def }) => def.name);
	assert.deepEqual(
		silent,
		[],
		`these Blur & Sharpen effects render as NO-OPS in the browser: ${silent.join(", ")}`,
	);
});

test("Sharpen and Median are not empty any more", () => {
	// The two that rendered nothing at all.
	for (const name of ["Sharpen", "Median"]) {
		const def = findByName(name);
		assert.ok(def, `${name} must exist in the catalogue`);
		const params: Record<string, number | string | boolean> = {};
		for (const control of def.controls) {
			params[control.key] =
				control.type === "range"
					? Math.max(control.min, Math.min(control.max, control.default + control.step))
					: control.default;
		}
		const filter = def.buildFilter(params).filter ?? "";
		assert.ok(
			filter.trim() !== "",
			`${name} must produce a browser filter - it used to emit nothing`,
		);
	}
});

test("an effect at zero strength may still be empty", () => {
	// The rule has an exception: a control at its zero default means the
	// effect is off, and an off effect SHOULD render nothing.
	const gaussian = findByName("Gaussian Blur");
	assert.ok(gaussian, "Gaussian Blur must exist");
	const zeroParams: Record<string, number | string | boolean> = {};
	for (const control of gaussian.controls) zeroParams[control.key] = control.default;
	const filter = gaussian.buildFilter(zeroParams).filter ?? "";
	// "Nothing" means an empty filter or a filter whose arguments are all
	// identity values (`blur(0px)`, `contrast(1)`, ...).
	const isNoop =
		filter.trim() === "" ||
		[...filter.matchAll(/[\w-]+\(([^)]*)\)/g)].every((m) =>
			m[1]
				.split(",")
				.map((v) => v.trim())
				.filter((v) => v !== "")
				.every((v) => v === "0" || v === "0px" || v === "0%" || v === "1"),
		);
	assert.ok(
		isNoop,
		`an effect with every control at zero must render nothing, got ${filter}`,
	);
});
