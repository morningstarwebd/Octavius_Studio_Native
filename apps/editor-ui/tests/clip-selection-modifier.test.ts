/**
 * TXT-008 — modifier-assisted multi-selection while a non-select tool
 * (e.g. Text Tool) is active.
 *
 * Contract: with Shift/Ctrl/Meta held, a clip click toggles that clip's
 * linked group in the selection (same semantics as the Select tool
 * branch). A plain click keeps the existing fallthrough behaviour:
 * select only the clicked clip. The tool itself stays active — no
 * automatic tool switching.
 *
 * RUN: node --import tsx --test tests/clip-selection-modifier.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	selectionAfterClipClick,
	toggleLinkedSelection,
} from "../src/features/editor/timeline/clip-selection";

test("shift-click adds the clicked clip to the selection", () => {
	assert.deepEqual(
		selectionAfterClipClick(["a"], "b", ["b"], { shiftKey: true }),
		["a", "b"],
	);
});

test("ctrl-click and meta-click behave like shift-click", () => {
	assert.deepEqual(
		selectionAfterClipClick(["a"], "b", ["b"], { ctrlKey: true }),
		["a", "b"],
	);
	assert.deepEqual(
		selectionAfterClipClick(["a"], "b", ["b"], { metaKey: true }),
		["a", "b"],
	);
});

test("modifier-click on an already-selected clip toggles its group off", () => {
	assert.deepEqual(
		selectionAfterClipClick(["a", "b", "c"], "b", ["b"], { shiftKey: true }),
		["a", "c"],
	);
	// Linked group toggles as one unit (D23 semantics preserved).
	assert.deepEqual(
		selectionAfterClipClick(["a", "b1", "b2"], "b1", ["b1", "b2"], { ctrlKey: true }),
		["a"],
	);
	assert.deepEqual(
		selectionAfterClipClick(["a"], "b1", ["b1", "b2"], { shiftKey: true }),
		["a", "b1", "b2"],
	);
});

test("plain click keeps fallthrough behaviour: only the clicked clip", () => {
	assert.deepEqual(selectionAfterClipClick(["a", "b"], "c", ["c"], {}), ["c"]);
	assert.deepEqual(
		selectionAfterClipClick(["a", "b"], "c", ["c"], { shiftKey: false, ctrlKey: false, metaKey: false }),
		["c"],
	);
});

test("toggleLinkedSelection semantics unchanged (regression pin)", () => {
	assert.deepEqual(toggleLinkedSelection(["a"], "b", ["b"]), ["a", "b"]);
	assert.deepEqual(toggleLinkedSelection(["a", "b"], "b", ["b"]), ["a"]);
});
