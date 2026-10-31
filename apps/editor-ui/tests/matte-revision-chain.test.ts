import test from "node:test";
import assert from "node:assert/strict";

import { revisionChain } from "../src/features/editor/rotoscope/browser/revision-chain";

test("the base generation is a one-element chain", () => {
	assert.deepEqual(revisionChain(1, () => undefined), [1]);
});

test("a linear history is walked newest → oldest", () => {
	const parents: Record<number, number> = { 4: 3, 3: 2, 2: 1 };
	assert.deepEqual(revisionChain(4, (v) => parents[v]), [4, 3, 2, 1]);
});

test("a missing revision record degrades to the base generation", () => {
	// v3's record is gone; we must not serve v2 as if it were v3.
	assert.deepEqual(revisionChain(3, () => undefined), [3, 1]);
});

test("a corrupt parent (cycle or non-decreasing) stops at the base", () => {
	assert.deepEqual(revisionChain(3, (v) => (v === 3 ? 3 : 2)), [3, 1]);
	assert.deepEqual(revisionChain(3, (v) => (v === 3 ? 9 : 1)), [3, 1]);
});

test("invalid versions produce no chain", () => {
	assert.deepEqual(revisionChain(0, () => 1), []);
	assert.deepEqual(revisionChain(-2, () => 1), []);
});
