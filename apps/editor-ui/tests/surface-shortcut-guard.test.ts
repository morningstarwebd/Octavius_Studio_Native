/**
 * Regression test for transport-shortcut arbitration (Program surface).
 * Run: node --import tsx --test tests/surface-shortcut-guard.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { canHandleSurfaceShortcut } from "../src/features/editor/hooks/surface-shortcut-guard";

function event(init: Partial<KeyboardEvent> = {}): KeyboardEvent {
	return {
		key: " ",
		defaultPrevented: false,
		altKey: false,
		ctrlKey: false,
		metaKey: false,
		repeat: false,
		target: null,
		...init,
	} as unknown as KeyboardEvent;
}

test("a plain key event is a Program transport shortcut", () => {
	assert.equal(canHandleSurfaceShortcut(event()), true);
	assert.equal(canHandleSurfaceShortcut(event({ key: "i" })), true);
});

test("a prevented, modified or repeated event is never a transport shortcut", () => {
	assert.equal(canHandleSurfaceShortcut(event({ defaultPrevented: true })), false);
	assert.equal(canHandleSurfaceShortcut(event({ ctrlKey: true })), false);
	assert.equal(canHandleSurfaceShortcut(event({ metaKey: true })), false);
	assert.equal(canHandleSurfaceShortcut(event({ altKey: true })), false);
	assert.equal(canHandleSurfaceShortcut(event({ repeat: true })), false);
	// Frame stepping is the one intentional repeatable shortcut.
	assert.equal(canHandleSurfaceShortcut(event({ repeat: true }), true), true);
});

test("Shift+I is handled by the guard as a plain key, not a browser modifier", () => {
	const shift = event({ key: "I", shiftKey: true } as Partial<KeyboardEvent>);
	assert.equal(canHandleSurfaceShortcut(shift), true);
});
