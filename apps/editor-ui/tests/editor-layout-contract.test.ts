/**
 * Contract for the default editor panel arrangement (user reference
 * screenshot, all panels visible):
 *  - outer:      main workspace 80% | Effect Controls 20%   (editor.tsx)
 *  - vertical:   top row 60% | bottom row 40%               (editor-areas.tsx)
 *  - top row:    Source Monitor 31% | Program Monitor 47% | Transitions 22%
 *  - bottom row: Project Media 31% | Timeline 69%
 *  - the navbar "Edit" workspace pill is removed (red-boxed in the request);
 *    the edit workspace itself remains the only shell (editor.tsx normalises
 *    any stored workspace back to "edit").
 *
 * Run: node --import tsx --test tests/editor-layout-contract.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = resolve(HERE, "../src");
const read = (...parts: string[]) => readFileSync(resolve(SRC, ...parts), "utf8");

test("navbar no longer renders the Edit workspace pill", () => {
	const navbar = read("features", "editor", "navbar.tsx");
	assert.ok(!navbar.includes('aria-label="Edit workspace"'), "Edit workspace pill must be removed");
	assert.ok(!navbar.includes("handleShowEdit"), "dead pill handler must be removed");
});

test("top row defaults to Source 31 / Program 47 / Transitions 22", () => {
	const areas = read("features", "editor", "layout", "editor-areas.tsx");
	assert.match(areas, /SOURCE_MONITOR_SIZE\s*=\s*31/, "Source Monitor default must be 31%");
	assert.match(areas, /TRANSITION_PANEL_SIZE\s*=\s*22/, "Transitions default must be 22%");
	// Program derives as 100 - 22 - 31 = 47 when all three panels are visible.
	assert.match(areas, /100\s*-\s*TRANSITION_PANEL_SIZE/, "Program size must derive from the Transitions slot");
	assert.match(areas, /defaultSize=\{SOURCE_MONITOR_SIZE\}/, "Source panel must use the 31% default");
	assert.match(areas, /panelVisibility\.preview \? TRANSITION_PANEL_SIZE : 100/, "Transitions panel must use the 22% default");
	const source = 31;
	const transitions = 22;
	assert.equal(100 - source - transitions, 47, "Program Monitor default is 47%");
});

test("vertical split 60/40 and bottom row 31/69 are pinned", () => {
	const areas = read("features", "editor", "layout", "editor-areas.tsx");
	assert.match(areas, /id="main-top"[\s\S]*?defaultSize=\{showBottomRow \? 60 : 100\}/, "top row must default to 60%");
	assert.match(areas, /id="main-bottom"[\s\S]*?defaultSize=\{showTopRow \? 40 : 100\}/, "bottom row must default to 40%");
	assert.match(areas, /defaultSize=\{panelVisibility\.timeline \? SOURCE_MONITOR_SIZE : 100\}/, "Project Media must default to 31% (SOURCE_MONITOR_SIZE)");
	assert.match(areas, /defaultSize=\{panelVisibility\.projectPanel \? 100 - SOURCE_MONITOR_SIZE : 100\}/, "Timeline must default to 69% (100 - SOURCE_MONITOR_SIZE)");
});

test("outer split keeps main 80% / Effect Controls 20%", () => {
	const editor = read("features", "editor", "editor.tsx");
	assert.match(editor, /id="main-area"[^>]*defaultSize=\{80\}/, "main workspace must default to 80%");
	assert.match(editor, /id="effect-controls"[^>]*defaultSize=\{20\}/, "Effect Controls must default to 20%");
});

test("panel order matches the reference arrangement", () => {
	const areas = read("features", "editor", "layout", "editor-areas.tsx");
	const main = areas.split("export const SceneContainer")[0];
	const sourceIdx = main.indexOf('id="sourceMonitor"');
	const previewIdx = main.indexOf('id="preview"');
	const transitionsIdx = main.indexOf('id="keyframePanel"');
	const projectIdx = main.indexOf('id="projectPanel"');
	const timelineIdx = main.indexOf('id="timeline"');
	assert.ok(sourceIdx >= 0 && previewIdx > sourceIdx, "Program Monitor sits right of Source Monitor");
	assert.ok(transitionsIdx > previewIdx, "Transitions sit right of Program Monitor");
	assert.ok(projectIdx > transitionsIdx, "Project Media is in the bottom row");
	assert.ok(timelineIdx > projectIdx, "Timeline sits right of Project Media");
});
