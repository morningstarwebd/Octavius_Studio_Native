/**
 * tests/color-tool-cards-f05.test.ts
 *
 * F-05 regression coverage: the six horizontal color tool cards
 * (wheels/curves/qualifier/mask/lens/tracker) must consume the shared
 * bridge `params`/`onUpdate` props instead of discarding them into
 * component-local state. Each card must read its canonical bridge paths
 * and write them back through onUpdate.
 *
 * RUN: node --import tsx --test tests/color-tool-cards-f05.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const TOOLS = join(HERE, "../src/features/editor/panels/color-workspace/tools");

/** Source with comments stripped — the guard scans code, not prose. */
function code(file: string): string {
	return readFileSync(join(TOOLS, file), "utf8")
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

const CARDS = [
	"color-wheels-card.tsx",
	"curves-card.tsx",
	"qualifier-card.tsx",
	"mask-card.tsx",
	"lens-transform-card.tsx",
	"tracker-card.tsx",
];

test("no tool card discards its bridge props", () => {
	for (const file of CARDS) {
		const src = code(file);
		assert.ok(!src.includes("_params"), `${file} must not discard params`);
		assert.ok(!src.includes("_onUpdate"), `${file} must not discard onUpdate`);
	}
});

test("color wheels read and write canonical colorWheelsAndMatch paths", () => {
	const src = code("color-wheels-card.tsx");
	assert.ok(src.includes("params.colorWheelsAndMatch"), "wheels must read bridge params");
	assert.ok(src.includes("wheelPositionToBias"), "drag must convert via canonical wheel math");
	assert.ok(src.includes("biasToWheelPosition"), "display must derive from stored r/g/b");
	for (const ch of ["r", "g", "b"]) {
		assert.ok(
			src.includes(`colorWheelsAndMatch.\${name}.${ch}`),
			`wheel drag must write .${ch}`,
		);
	}
	assert.ok(src.includes('onUpdate("colorWheelsAndMatch", {})'), "reset must clear via bridge");
});

test("curves read rgbCurves points and reset writes identity via bridge", () => {
	const src = code("curves-card.tsx");
	assert.ok(src.includes("params.rgbCurves"), "curves must read bridge params");
	assert.ok(src.includes("rgbCurves.${channelKey}"), "reset must write the channel curve");
});

test("qualifier writes canonical refine/showMask paths", () => {
	const src = code("qualifier-card.tsx");
	assert.ok(src.includes('onUpdate("qualifier.refine.blur"'), "blur must write via bridge");
	assert.ok(src.includes('onUpdate("qualifier.refine.feather"'), "feather must write via bridge");
	assert.ok(
		src.includes('onUpdate("qualifier.correction.showMask"'),
		"showMatte must write via bridge",
	);
});

test("mask writes canonical mask.* paths", () => {
	const src = code("mask-card.tsx");
	for (const key of ["feather", "opacity", "inverted"]) {
		assert.ok(src.includes(`onUpdate("mask.${key}"`), `mask must write mask.${key}`);
	}
	assert.ok(src.includes("params.mask"), "mask must read bridge params");
});

test("lens and tracker persist settings through the bridge", () => {
	const lens = code("lens-transform-card.tsx");
	assert.ok(lens.includes('onUpdate("lens.distortion"'), "lens must write via bridge");
	assert.ok(
		lens.includes('onUpdate("chromaticAberration.amount"'),
		"chromatic aberration must write via bridge",
	);
	assert.ok(lens.includes("params.lens"), "lens must read bridge params");

	const tracker = code("tracker-card.tsx");
	assert.ok(tracker.includes('onUpdate("tracker.mode"'), "tracker mode must write via bridge");
	assert.ok(tracker.includes('onUpdate("tracker.motion"'), "tracker motion must write via bridge");
	assert.ok(tracker.includes("params.tracker"), "tracker must read bridge params");
});
