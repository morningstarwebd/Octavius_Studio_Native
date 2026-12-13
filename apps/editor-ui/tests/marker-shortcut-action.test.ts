/**
 * NAV-02: marker key bindings must match the menu labels
 * (M = add, Shift+M = next, Ctrl+Shift+M = previous). The decision is a
 * pure function so the binding table is testable without a DOM.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

import { markerShortcutAction } from "../src/features/editor/panels/marker-shortcut-action";

const ev = (over: Partial<Parameters<typeof markerShortcutAction>[0]> = {}) => ({
	key: "m",
	shiftKey: false,
	ctrlKey: false,
	metaKey: false,
	altKey: false,
	...over,
});

test("plain M adds a marker; Shift+M goes next; Ctrl+Shift+M goes previous", () => {
	assert.equal(markerShortcutAction(ev()), "add");
	assert.equal(markerShortcutAction(ev({ key: "M" })), "add");
	assert.equal(markerShortcutAction(ev({ key: "M", shiftKey: true })), "next");
	assert.equal(markerShortcutAction(ev({ key: "M", shiftKey: true, ctrlKey: true })), "previous");
});

test("non-marker chords and keys are not marker shortcuts", () => {
	assert.equal(markerShortcutAction(ev({ ctrlKey: true })), null);
	assert.equal(markerShortcutAction(ev({ metaKey: true })), null);
	assert.equal(markerShortcutAction(ev({ altKey: true, shiftKey: true })), null);
	assert.equal(markerShortcutAction(ev({ key: "x" })), null);
	assert.equal(markerShortcutAction(ev({ key: "/" })), null);
});
