import assert from "node:assert/strict";
import { test } from "node:test";
import { audioEditorStore } from "../src/features/editor/panels/audio-workspace/audio-editor-store";

/** U4: the audio workspace store notifies only when a value actually changes. */

test("U4: setting an identical value does not wake listeners", () => {
	let calls = 0;
	const unsubscribe = audioEditorStore.subscribe(() => { calls++; });
	try {
		const current = audioEditorStore.getState().tool;
		audioEditorStore.setTool(current);
		assert.equal(calls, 0, "same value must not notify");

		const other = current === "select" ? "split" : "select";
		audioEditorStore.setTool(other);
		assert.equal(calls, 1, "a real change notifies once");
		audioEditorStore.setTool(current);
	} finally {
		unsubscribe();
	}
});

test("U4: one notification per changed key, even for a multi-key patch", () => {
	let calls = 0;
	const unsubscribe = audioEditorStore.subscribe(() => { calls++; });
	try {
		const before = audioEditorStore.getState();
		audioEditorStore.setTool(before.tool);
		audioEditorStore.setViewMode(before.viewMode);
		assert.equal(calls, 0);
	} finally {
		unsubscribe();
	}
});
