/**
 * tests/recent-history-equality.test.ts
 *
 * D35: the history hook must keep the previous array when the entries did not
 * change, otherwise every engine notification re-renders the history panel.
 *
 * RUN: node --import tsx --test tests/recent-history-equality.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { recentHistoryEqual } from "../src/features/editor/utils/history-equal";

test("D35: equal content in different arrays compares equal (identity is kept)", () => {
	const a = [{ commandType: "MOVE_CLIP", description: "Move", detail: "clip" }];
	const b = [{ commandType: "MOVE_CLIP", description: "Move", detail: "clip" }];
	assert.notEqual(a, b);
	assert.equal(recentHistoryEqual(a, b), true);
});

test("D35: a changed entry, a changed detail or a different length is a change", () => {
	const base = [{ commandType: "MOVE_CLIP", detail: "clip" }];
	assert.equal(recentHistoryEqual(base, [{ commandType: "TRIM_CLIP", detail: "clip" }]), false);
	assert.equal(recentHistoryEqual(base, [{ commandType: "MOVE_CLIP", detail: "track" }]), false);
	assert.equal(recentHistoryEqual(base, []), false);
	assert.equal(recentHistoryEqual([], base), false);
});

test("D35: empty histories are equal", () => {
	assert.equal(recentHistoryEqual([], []), true);
});
