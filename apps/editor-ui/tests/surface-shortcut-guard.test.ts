/**
 * Regression test for transport-shortcut arbitration.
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

test("exactly one surface owns a key for a given panel selection", () => {
	assert.equal(canHandleSurfaceShortcut(event(), "source", "source"), true);
	assert.equal(canHandleSurfaceShortcut(event(), "program", "source"), false);
	assert.equal(canHandleSurfaceShortcut(event(), "program", null), true);
	assert.equal(canHandleSurfaceShortcut(event(), "source", null), false);
	assert.equal(canHandleSurfaceShortcut(event(), "program", "timeline"), true);
});

test("a prevented, modified or repeated event is never a transport shortcut", () => {
	assert.equal(canHandleSurfaceShortcut(event({ defaultPrevented: true }), "program", null), false);
	assert.equal(canHandleSurfaceShortcut(event({ ctrlKey: true }), "source", "source"), false);
	assert.equal(canHandleSurfaceShortcut(event({ metaKey: true }), "source", "source"), false);
	assert.equal(canHandleSurfaceShortcut(event({ altKey: true }), "program", null), false);
	assert.equal(canHandleSurfaceShortcut(event({ repeat: true }), "source", "source"), false);
	// Frame stepping is the one intentional repeatable shortcut.
	assert.equal(canHandleSurfaceShortcut(event({ repeat: true }), "source", "source", true), true);
});

test("Shift+I is handled by the guard as a plain source key, not a browser modifier", () => {
	const shift = event({ key: "I", shiftKey: true } as Partial<KeyboardEvent>);
	assert.equal(canHandleSurfaceShortcut(shift, "source", "source"), true);
	assert.equal(canHandleSurfaceShortcut(shift, "program", "source"), false);
});
