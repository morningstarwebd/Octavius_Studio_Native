/**
 * tests/hsl-feather-contract.test.ts
 *
 * Contract: the HSL Secondary key mask has a CANONICAL feather field.
 *
 * ── The defect ──────────────────────────────────────────────────────────
 *
 * The feather of the HSL key mask was a CONSTANT buried in the renderers:
 * 2 % of the key range width, floored at 0.005 of the full range. It was
 * hard-coded in the Rust CPU renderer, in the WGSL kernel and in the
 * browser GLSL — so there was no field to change, no control to move, and
 * no way for the browser path and the shell to agree on it.
 *
 * The field is `hslSecondary.refine.feather` (0..100, expressed as a
 * PERCENTAGE OF THE KEY RANGE WIDTH). The canonical default is 2, which
 * reproduces the previous hard-coded behaviour exactly — same pixels.
 */

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
	LUMETRI_DEFAULTS,
	clampLumetriParams,
} from "../src/features/editor/engine/lumetri-types";
import { VIDEO_EFFECTS } from "../src/features/editor/data/video-effects";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");

// The `RefineParams` interface now lives in the split module's declaration part.
// The module path is unchanged for imports; only the source-text location moved.
const TYPES_SRC = join(SRC, "engine/lumetri-types/model.ts");
const EFFECTS_SRC = join(SRC, "data/video-effects.ts");
const WRAPPER_SRC = join(SRC, "render/gpu-video-wrapper.tsx");

function read(path: string): string {
	return readFileSync(path, "utf8");
}

/** Source with comments stripped, so prose cannot satisfy a code guard. */
function code(path: string): string {
	return read(path)
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

test("the model has a canonical feather field on the HSL refine block", () => {
	assert.equal(
		typeof LUMETRI_DEFAULTS.hslSecondary.refine.feather,
		"number",
		"the canonical default must exist",
	);
	assert.equal(
		LUMETRI_DEFAULTS.hslSecondary.refine.feather,
		2,
		"the default must be 2 — the 2 % of range width the renderers hard-coded",
	);
});

test("the feather is clamped into 0..100 like every other refine value", () => {
	const clamped = clampLumetriParams({
		...(LUMETRI_DEFAULTS as any),
		hslSecondary: {
			...(LUMETRI_DEFAULTS.hslSecondary as any),
			refine: { denoise: 0, blur: 0, feather: 500 },
		},
	});
	assert.equal(clamped.hslSecondary.refine.feather, 100);
	const low = clampLumetriParams({
		...(LUMETRI_DEFAULTS as any),
		hslSecondary: {
			...(LUMETRI_DEFAULTS.hslSecondary as any),
			refine: { denoise: 0, blur: 0, feather: -5 },
		},
	});
	assert.equal(low.hslSecondary.refine.feather, 0);
});

test("the Lumetri control list exposes the feather", () => {
	const lumetri = VIDEO_EFFECTS.find((e) => e.id === "cc-lumetri");
	assert.ok(lumetri, "the Lumetri effect definition must exist");
	const control = lumetri.controls.find(
		(c) => c.key === "hslSecondary.refine.feather",
	);
	assert.ok(control, "the feather control must exist");
	assert.equal(control.type, "range");
	assert.equal(control.default, 2, "the control default must be the canonical 2");
	assert.equal(control.min, 0);
	assert.equal(control.max, 100);
});

test("the browser GLSL reads the feather instead of hard-coding it", () => {
	// The mega-shader is assembled from the `mega-shader/` modules at import
	// time; read every module so the guard sees the real sources.
	const shaderDir = join(SRC, "render/gpu-video-wrapper/mega-shader");
	const shaderSource = readdirSync(shaderDir)
		.filter((file) => file.endsWith(".ts"))
		.map((file) => code(join(shaderDir, file)))
		.join("\n");
	const wrapper =
		code(WRAPPER_SRC) +
		"\n" +
		shaderSource +
		"\n" +
		code(join(SRC, "render/gpu-video-wrapper/uniforms.ts")) +
		"\n" +
		code(join(SRC, "render/gpu-video-wrapper/upload.ts"));
	assert.ok(
		wrapper.includes("uniform float u_hslFeather"),
		"the shader must declare the feather uniform",
	);
	assert.ok(
		wrapper.includes("hsl.refine?.feather"),
		"the uniform must be fed from the canonical field",
	);
	assert.ok(
		wrapper.includes('f("u_hslFeather"'),
		"the uniform must be uploaded",
	);
	// The old hard-coded 2 % must be gone from the mask maths: with the
	// canonical default of 2 the shader computes 2 * 0.01 = 0.02, which is
	// exactly the constant that was there before.
	assert.ok(
		!wrapper.includes("gHWidth * 0.02") &&
			!wrapper.includes("gSWidth * 0.02") &&
			!wrapper.includes("gLWidth * 0.02"),
		"the hard-coded 2 % feather must not survive",
	);
	assert.ok(
		wrapper.includes("gHWidth * gFeatherPct") &&
			wrapper.includes("gSWidth * gFeatherPct") &&
			wrapper.includes("gLWidth * gFeatherPct"),
		"every axis must feather by the canonical value",
	);
});

test("the canonical default reproduces the previous hard-coded behaviour", () => {
	// 2 (percent) -> 0.02 of the range width, floored at 0.005 — the exact
	// formula the renderers used.
	const featherPct = LUMETRI_DEFAULTS.hslSecondary.refine.feather * 0.01;
	assert.equal(featherPct, 0.02);
	const width = 0.5;
	assert.equal(Math.max(0.005, width * featherPct), Math.max(0.005, width * 0.02));
});

test("the field is declared in the model, not only implied by the control", () => {
	const types = code(TYPES_SRC);
	assert.ok(
		/feather\s*:\s*number/.test(types),
		"RefineParams must declare the feather field",
	);
});
