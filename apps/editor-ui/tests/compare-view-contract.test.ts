/**
 * tests/compare-view-contract.test.ts
 *
 * Contract: the monitor accepts the compare side as a render input.
 *
 * NOTE (2026-12-16 dead-code removal): the `panels/color-workspace` compare
 * surface (`preview-surface.tsx` + `divider-handle.tsx`) was removed by commit
 * `42c477f58`. The four contracts that pinned that removed surface are deleted
 * with it. The contract it depended on — the monitor publishing the compare
 * side and accepting a `grade` render input — still lives in
 * `scene/scene.tsx` and `player/monitor-compare.tsx`, and is pinned below.
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");

const SCENE_SRC = join(SRC, "scene/scene.tsx");
const COMPARE_SRC = join(SRC, "player/monitor-compare.tsx");

function read(path: string): string {
	return readFileSync(path, "utf8");
}

/** Source with comments stripped, so prose cannot satisfy a code guard. */
function code(path: string): string {
	return read(path)
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

test("the monitor accepts the compare side as a render input", () => {
	const scene = code(SCENE_SRC);
	assert.ok(
		scene.includes("MonitorCompareProvider"),
		"the monitor must publish the compare side to the render layer",
	);
	assert.ok(
		scene.includes("grade"),
		"the monitor must accept the grade (render input) as a prop",
	);
	const compare = read(COMPARE_SRC);
	assert.ok(
		compare.includes('"original"') && compare.includes('"graded"'),
		"the compare side must name both the graded and the ungraded render input",
	);
});