/**
 * Horizontal bar panel: REMOVED by explicit user direction (supersedes
 * TXT-009, which had required mounting it on large screens). The bottom
 * Preset/Words/Styles/Colors/Stroke/Shadow bar (ControlItemHorizontal)
 * must NOT be mounted in editor.tsx. Component files remain on disk
 * unmounted for now; the two component-internal tests below still pin
 * their (now unreachable) behaviour if resuscitated.
 *
 * RUN: node --import tsx --test tests/horizontal-bar-mount.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const EDITOR_SRC = join(HERE, "../src/features/editor/editor.tsx");
const BAR_SRC = join(
	HERE,
	"../src/features/editor/control-item-horizontal/part_02.tsx",
);

function codeOnly(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/\/\/.*$/gm, "");
}

test("editor.tsx does NOT mount ControlItemHorizontal (user-directed removal)", () => {
	const src = codeOnly(readFileSync(EDITOR_SRC, "utf8"));
	assert.ok(
		!src.includes("ControlItemHorizontal"),
		"ControlItemHorizontal must not be imported or mounted in editor.tsx (panel removed by user direction)",
	);
});

test("menu clicks record the selected feature on large screens too", () => {
	const src = codeOnly(readFileSync(BAR_SRC, "utf8"));
	const handlerIdx = src.indexOf("handleMenuItemClick");
	assert.ok(handlerIdx >= 0, "handleMenuItemClick not found");
	const handler = src.slice(handlerIdx, handlerIdx + 420);
	assert.ok(
		handler.includes("setTypeControlItem(menuItem)"),
		"handleMenuItemClick must record the selected feature",
	);
	// The feature recording must not be gated behind the small-screen-only
	// drawer branch: setTypeControlItem appears before any
	// `if (!isLargeScreen)` guard inside the handler, or unconditionally.
	const guardIdx = handler.indexOf("if (!isLargeScreen)");
	const setIdx = handler.indexOf("setTypeControlItem(menuItem)");
	assert.ok(
		guardIdx === -1 || setIdx < guardIdx,
		"setTypeControlItem must run on large screens too (not only inside the !isLargeScreen drawer branch)",
	);
});

test("large-screen inline feature panel renders ControlItem", () => {
	const src = codeOnly(readFileSync(BAR_SRC, "utf8"));
	assert.ok(
		src.includes("isLargeScreen && typeControlItem"),
		"large-screen inline ControlItem panel missing (feature panels would be unreachable on desktop)",
	);
});
