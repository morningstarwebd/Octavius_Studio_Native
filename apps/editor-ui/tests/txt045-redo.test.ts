/**
 * TXT-045 — undo/redo correction verification.
 *
 * Engine-level round-trips (size/text/fill), redo-stack clearing on
 * new edit, boundary no-ops, and shortcut combo normalization
 * (Ctrl+Shift+Z / Ctrl+Y). TXT-039's browser redo failure is
 * re-examined in the browser gate with correct CDP modifiers.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { EngineStoreClass, createEmptyProject } from "../src/features/editor/engine/engine-core";
import { addClip, updateDetails } from "../src/features/editor/engine/commands";
import { comboFromKeyEvent } from "../src/features/editor/hooks/shortcut-bindings";

function seeded() {
	const store = new EngineStoreClass(createEmptyProject());
	const trackId = Object.keys(store.getState().tracks)[0]!;
	const clipId = "txt045_clip";
	store.dispatch(addClip({
		id: clipId, type: "caption" as const, trackId, name: "Caption",
		display: { from: 0, to: 2000 }, trim: { from: 0, to: 2000 },
		transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
		details: { text: "B1", fontSize: 80, color: "#FF0000" },
		appliedEffects: [], effectIds: [], keyframeIds: [],
	} as any, trackId));
	const details = () => store.getState().clips[clipId]!.details as any;
	return { store, clipId, details };
}

test("size edit undo->redo round-trip", () => {
	const { store, clipId, details } = seeded();
	store.dispatch(updateDetails(clipId, { fontSize: 81 }));
	assert.equal(details().fontSize, 81);
	store.undo();
	assert.equal(details().fontSize, 80);
	assert.equal(store.canRedo, true);
	store.redo();
	assert.equal(details().fontSize, 81);
	assert.equal(store.canRedo, false);
	assert.equal(store.canUndo, true);
});

test("text and fill edits undo->redo round-trip", () => {
	const { store, clipId, details } = seeded();
	store.dispatch(updateDetails(clipId, { text: "B2" }));
	store.dispatch(updateDetails(clipId, { color: "#00FF00" }));
	store.undo();
	assert.equal(details().color, "#FF0000");
	store.undo();
	assert.equal(details().text, "B1");
	store.redo();
	assert.equal(details().text, "B2");
	store.redo();
	assert.equal(details().color, "#00FF00");
});

test("new edit clears redo stack", () => {
	const { store, clipId, details } = seeded();
	store.dispatch(updateDetails(clipId, { fontSize: 81 }));
	store.undo();
	assert.equal(store.canRedo, true);
	store.dispatch(updateDetails(clipId, { fontSize: 82 }));
	assert.equal(store.canRedo, false);
	store.redo();
	assert.equal(details().fontSize, 82);
});

test("boundaries are safe no-ops", () => {
	const { store, details } = seeded();
	const before = details().fontSize;
	store.redo();
	assert.equal(details().fontSize, before);
	const fresh = new EngineStoreClass(createEmptyProject());
	fresh.undo();
	fresh.redo();
	assert.equal(fresh.canUndo, false);
	assert.equal(fresh.canRedo, false);
});

test("shortcut combos normalize redo bindings", () => {
	assert.equal(comboFromKeyEvent({ key: "Z", ctrlKey: true, metaKey: false, shiftKey: true, altKey: false }), "mod+shift+z");
	assert.equal(comboFromKeyEvent({ key: "z", ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }), "mod+z");
	assert.equal(comboFromKeyEvent({ key: "y", ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }), "mod+y");
});
