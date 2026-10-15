/**
 * tests/native-gesture-batch-contract.test.ts
 *
 * One slider drag = one undoable intent, on both stacks. Without a gesture
 * batch each RAF tick dispatch costs its own undo entry locally and natively,
 * so undoing a drag takes dozens of presses. These tests pin the batch
 * open/close semantics with injected seams (no store, no Tauri).
 *
 * RUN: node --import tsx --test tests/native-gesture-batch-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createGestureBatch,
	editGestureBatch,
	type GestureBatchDeps,
} from "../src/features/editor/bridge/native-gesture-batch";

function makeDeps(
	overrides: Partial<GestureBatchDeps> = {},
): { deps: GestureBatchDeps; calls: string[] } {
	const calls: string[] = [];
	const deps: GestureBatchDeps = {
		isShell: () => true,
		beginLocal: () => {
			calls.push("beginLocal");
		},
		endLocal: (description?: string) => {
			calls.push(`endLocal:${description ?? ""}`);
		},
		cancelLocal: () => {
			calls.push("cancelLocal");
		},
		beginNative: () => {
			calls.push("beginNative");
			return Promise.resolve(null);
		},
		endNative: () => {
			calls.push("endNative");
			return Promise.resolve(null);
		},
		cancelNative: () => {
			calls.push("cancelNative");
			return Promise.resolve(null);
		},
		...overrides,
	};
	return { deps, calls };
}

test("a gesture opens both legs and closes as one entry", () => {
	const { deps, calls } = makeDeps();
	const batch = createGestureBatch(deps);

	assert.equal(batch.isOpen(), false);
	batch.begin();
	assert.equal(batch.isOpen(), true);
	batch.end("Brightness");
	assert.equal(batch.isOpen(), false);
	assert.deepEqual(calls, [
		"beginLocal",
		"beginNative",
		"endLocal:Brightness",
		"endNative",
	]);
});

test("begin/end/cancel are idempotent (a missed commit cannot corrupt history)", () => {
	const { deps, calls } = makeDeps();
	const batch = createGestureBatch(deps);

	batch.end("stray");
	batch.cancel();
	assert.deepEqual(calls, [], "closing a closed batch touches nothing");

	batch.begin();
	batch.begin();
	assert.deepEqual(
		calls,
		["beginLocal", "beginNative"],
		"a second begin joins, never nests",
	);

	batch.cancel();
	assert.deepEqual(calls, [
		"beginLocal",
		"beginNative",
		"cancelLocal",
		"cancelNative",
	]);
	batch.end("after-cancel");
	assert.equal(calls.length, 4, "end after cancel is a safe no-op");
});

test("outside the shell only the local leg batches", () => {
	const { deps, calls } = makeDeps({ isShell: () => false });
	const batch = createGestureBatch(deps);

	batch.begin();
	batch.end("Volume");
	assert.deepEqual(calls, ["beginLocal", "endLocal:Volume"]);
});

test("a failing native leg never breaks the gesture", async () => {
	const { deps, calls } = makeDeps({
		beginNative: () => {
			calls.push("beginNative");
			return Promise.reject(new Error("ipc down"));
		},
		endNative: () => {
			calls.push("endNative");
			return Promise.reject(new Error("ipc down"));
		},
	});
	const batch = createGestureBatch(deps);

	assert.doesNotThrow(() => {
		batch.begin();
		batch.end("Contrast");
	});
	assert.deepEqual(calls, ["beginLocal", "beginNative", "endLocal:Contrast", "endNative"]);
	await new Promise((resolve) => setTimeout(resolve, 10));
	assert.equal(batch.isOpen(), false, "rejections settle outside the gesture");
});

test("the production singleton starts closed", () => {
	assert.equal(editGestureBatch.isOpen(), false);
});

test("the effect panel wires every slider gesture into the batch", async () => {
	// Static pin: the wiring that makes one-drag-one-entry real. PropertyRow
	// (every adjustment/volume/crop slider) and the generic effect-param
	// slider must open on pointer-down and record on commit, and the panel
	// must close a torn-down gesture on unmount. Since P4 the open/commit
	// go through the effect-drag gesture (batch + preview-follow window +
	// single release refresh), so the pins target the gesture helpers —
	// with the batch calls pinned at their definition site.
	const { readFileSync } = await import("node:fs");
	const { dirname, join } = await import("node:path");
	const { fileURLToPath } = await import("node:url");
	const testDir = dirname(fileURLToPath(import.meta.url));
	const panel = readFileSync(
		join(
			testDir,
			"../src/features/editor/panels/effect-controls-panel.tsx",
		),
		"utf8",
	);
	const gesture = readFileSync(
		join(testDir, "../src/features/editor/player/effect-drag.ts"),
		"utf8",
	);
	assert.ok(
		panel.includes("onPointerDown={() => onGestureBegin?.()}"),
		"PropertyRow sliders must open the gesture on pointer-down",
	);
	assert.ok(
		panel.includes("onValueCommit={() => onGestureEnd?.(label)}"),
		"PropertyRow sliders must record the gesture on commit",
	);
	assert.ok(
		panel.includes("beginEffectDrag()"),
		"generic effect-param sliders must open the gesture",
	);
	assert.ok(
		panel.includes("endEffectDrag("),
		"the panel must close the gesture (commit wiring + unmount cleanup)",
	);
	assert.ok(
		panel.includes("tickEffectDrag()"),
		"slider ticks must drive preview follow while the batch holds the revision flat",
	);
	assert.ok(
		gesture.includes("editGestureBatch.begin()"),
		"the gesture open must open the durability batch (one undo entry)",
	);
	assert.ok(
		gesture.includes("editGestureBatch.end("),
		"the gesture commit must record the batch",
	);
	assert.ok(
		gesture.includes("setEffectDragGestureActive("),
		"the gesture must own the preview-follow window",
	);
});
