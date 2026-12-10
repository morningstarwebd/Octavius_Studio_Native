/**
 * tests/clip-selection.test.ts
 *
 * D23: modifier-click ADD selected the whole linked clip group, but
 * toggle-OFF removed only the clicked clip, leaving the companion selected.
 *
 * RUN: node --import tsx --test tests/clip-selection.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { toggleLinkedSelection } from "../src/features/editor/timeline/clip-selection";

const HERE = dirname(fileURLToPath(import.meta.url));

test("D23: toggle-off removes the whole linked group, not just the clicked clip", () => {
	const selection = ["a-video", "a-audio"];
	assert.deepEqual(toggleLinkedSelection(selection, "a-video", ["a-video", "a-audio"]), []);
});

test("D23: toggle-on adds the linked group without duplicates", () => {
	assert.deepEqual(
		toggleLinkedSelection(["other"], "a-video", ["a-video", "a-audio"]),
		["other", "a-video", "a-audio"],
	);
	assert.deepEqual(
		toggleLinkedSelection(["a-audio"], "a-video", ["a-video", "a-audio"]),
		["a-audio", "a-video"],
	);
});

test("D23: an unlinked clip still toggles as a single item", () => {
	assert.deepEqual(toggleLinkedSelection(["x"], "x", ["x"]), []);
	assert.deepEqual(toggleLinkedSelection([], "x", ["x"]), ["x"]);
});

test("D23: the click handler uses the shared toggle", () => {
	const code = readFileSync(
		join(HERE, "../src/features/editor/timeline/timeline-clip-interactions.ts"),
		"utf8",
	);
	assert.match(code, /toggleLinkedSelection\(currentSelection, clipId/);
});
