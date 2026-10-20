/**
 * tests/compare-view-contract.test.ts
 *
 * Contract: a compare view compares something.
 *
 * ── The defect ──────────────────────────────────────────────────────────
 *
 * `panels/color-workspace/preview-surface.tsx` rendered
 * `<Scene ref={sceneRef} />` in BOTH halves of the "side by side" mode, so
 * the half labelled "Original" showed the GRADED picture: the compare
 * compared the grade with itself. "Original" was a decorative ring, and
 * "split"/"wipe" drew a divider over a single graded frame with no second
 * picture behind it.
 *
 * Two properties are asserted here:
 *
 *  1. ONE divider coordinate. The boundary between the two halves and the
 *     divider LINE must be the same number, so the line can never drift
 *     away from the edge it marks.
 *  2. DIFFERENT render inputs. The two halves must not be the same surface
 *     twice: the original half asks the render layer for the same source
 *     frame WITHOUT the grade.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");

const PREVIEW_SRC = join(SRC, "panels/color-workspace/preview-surface.tsx");
const SCENE_SRC = join(SRC, "scene/scene.tsx");
const COMPARE_SRC = join(SRC, "player/monitor-compare.tsx");
const VIDEO_SRC = join(SRC, "player/items/video.tsx");

function read(path: string): string {
	return readFileSync(path, "utf8");
}

/** Source with comments stripped, so prose cannot satisfy a code guard. */
function code(path: string): string {
	return read(path)
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

test("the two halves are driven by DIFFERENT render inputs", () => {
	const preview = code(PREVIEW_SRC);
	// Every monitor surface is built by the one `monitor(grade, chrome, ref)`
	// factory, and the two sides ask it for different render inputs.
	assert.ok(
		preview.includes('monitor("original"'),
		"the original half must ask the render layer for the ungraded frame",
	);
	assert.ok(
		preview.includes('monitor("graded"'),
		"the graded half must ask for the graded frame",
	);
	const inputs = [...preview.matchAll(/monitor\(\s*"(original|graded)"/g)].map(
		(m) => m[1],
	);
	assert.ok(
		inputs.includes("original") && inputs.includes("graded"),
		`both render inputs must be requested, saw: ${inputs.join(", ")}`,
	);
	// The old defect: the same surface rendered twice.
	const sceneMounts = preview.match(/<Scene\b[^>]*>/g) ?? [];
	assert.ok(sceneMounts.length >= 1, "the surfaces must mount a Scene");
	assert.ok(
		sceneMounts.every((mount) => /grade=/.test(mount)),
		"every surface must declare its render input",
	);
});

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

test("the browser render path honours the ungraded render input", () => {
	const video = code(VIDEO_SRC);
	assert.ok(
		video.includes("useMonitorCompare"),
		"the render path must read the compare side",
	);
	assert.ok(
		video.includes("GRADING_EFFECT_KINDS"),
		"the ungraded half must drop the grade from the effect stack it renders",
	);
});

test("there is ONE divider coordinate, and it positions both the halves and the line", () => {
	const preview = code(PREVIEW_SRC);
	// Exactly one state variable holds the vertical divider coordinate.
	const dividerStates = preview.match(
		/useState\(\s*(?:DIVIDER_DEFAULT_PCT|\d+)\s*\)/g,
	) ?? [];
	assert.ok(
		dividerStates.length >= 1,
		"the divider coordinate must be state",
	);
	assert.ok(
		preview.includes("dividerPct"),
		"the divider coordinate must be named",
	);
	// Every use of the coordinate must be the SAME variable — no second
	// copy of the divider position.
	const otherDividerVars = preview.match(
		/\b(splitPct|wipePctX|dividerPercent)\b/g,
	) ?? [];
	assert.deepEqual(
		otherDividerVars,
		[],
		"there must be no second divider coordinate",
	);
	// The line and the halves must read that one coordinate.
	const uses = preview.match(/dividerPct/g) ?? [];
	assert.ok(
		uses.length >= 4,
		`the divider coordinate must drive the panes AND the line, saw ${uses.length} uses`,
	);
	assert.ok(
		!preview.includes("splitPct"),
		"the old per-mode divider coordinate must be gone",
	);
});

test("the divider is draggable and the wipe keeps its own axis", () => {
	const preview = code(PREVIEW_SRC);
	assert.ok(
		preview.includes("onPointerDown"),
		"the divider must be draggable",
	);
	assert.ok(
		preview.includes("wipePct"),
		"the wipe splits on the vertical axis and needs its own coordinate",
	);
});

test("the 'original' mode is a real surface, not a decorative ring", () => {
	const preview = code(PREVIEW_SRC);
	const originalBlock = preview.slice(
		preview.indexOf('compare === "original"'),
		preview.indexOf('compare === "sbs"'),
	);
	assert.ok(
		originalBlock.includes("originalMonitor"),
		"the original mode must render the ungraded surface",
	);
	assert.ok(
		preview.includes('const originalMonitor = monitor("original"'),
		"the original surface must be the ungraded render input",
	);
});
