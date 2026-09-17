import { test } from "node:test";
import assert from "node:assert/strict";
import {
	deriveFinalMatte,
	commandCoversFrame,
	newCommandId,
} from "../src/features/editor/rotoscope/browser/commands";
import type { RotoscopeCommand } from "../src/features/editor/rotoscope/browser/types";

function blank(w: number, h: number): Uint8Array {
	return new Uint8Array(w * h);
}

function full(w: number, h: number): Uint8Array {
	const a = new Uint8Array(w * h);
	a.fill(255);
	return a;
}

function addStroke(frameIndex: number, type: "add" | "erase"): RotoscopeCommand {
	return {
		id: newCommandId(),
		kind: "brushStroke",
		scope: { kind: "current", frameIndex },
		type,
		brushSize: 4,
		opacity: 1,
		feather: 0,
		points: [[0.5, 0.5]],
		createdAt: Date.now(),
	};
}

test("deriveFinalMatte folds an add brush stroke onto the AI base matte", () => {
	const w = 10;
	const h = 10;
	const base = blank(w, h);
	const out = deriveFinalMatte(base, w, h, [addStroke(3, "add")], 3);
	assert.ok(out.some((v) => v > 0), "brush stroke should paint coverage");
});

test("commandCoversFrame honours the current-frame scope", () => {
	const cmd = addStroke(3, "add");
	assert.equal(commandCoversFrame(cmd, 3), true);
	assert.equal(commandCoversFrame(cmd, 4), false);
});

test("an erase brush stroke removes coverage from a filled base", () => {
	const w = 10;
	const h = 10;
	const base = full(w, h);
	const out = deriveFinalMatte(base, w, h, [addStroke(0, "erase")], 0);
	assert.ok(out.some((v) => v < 255), "erase should punch a hole in the matte");
});

test("deriveFinalMatte is non-destructive (base matte is unchanged)", () => {
	const w = 10;
	const h = 10;
	const base = blank(w, h);
	const snapshot = base.slice();
	deriveFinalMatte(base, w, h, [addStroke(1, "add")], 1);
	assert.deepEqual(base, snapshot, "base alpha must not be mutated in place");
});
