/**
 * Screen-recording shortcut bindings (parity row 11.6).
 *
 * The recording actions must travel through the central shortcut registry, and
 * a rebinding must survive a remount. Storage is injected so the test never
 * depends on a browser.
 */

import assert from "node:assert/strict";
import { test } from "node:test";
import {
	comboFromKeyEvent,
	formatCombo,
	normalizeCombo,
	readShortcutOverrides,
	writeShortcutOverrides,
} from "../src/features/editor/hooks/shortcut-bindings";
import {
	findShortcutConflict,
	getRegisteredShortcuts,
	registerShortcut,
	setShortcutBinding,
} from "../src/features/editor/hooks/use-shortcuts";

function memoryStorage(initial: Record<string, string> = {}) {
	const data = new Map(Object.entries(initial));
	return {
		data,
		getItem: (key: string) => data.get(key) ?? null,
		setItem: (key: string, value: string) => {
			data.set(key, value);
		},
	};
}

test("combos normalise modifiers into one canonical order", () => {
	assert.equal(normalizeCombo("Ctrl+Shift+Z"), "mod+shift+z");
	assert.equal(normalizeCombo("shift alt mod k"), "alt+mod+shift+k");
	assert.equal(normalizeCombo("Space"), "space");
	assert.equal(normalizeCombo("Cmd+D"), "mod+d");
	assert.equal(normalizeCombo(""), "");
});

test("key events become combos, modifier-only presses wait", () => {
	assert.equal(
		comboFromKeyEvent({
			key: " ",
			ctrlKey: false,
			metaKey: false,
			shiftKey: false,
			altKey: false,
		}),
		"space",
	);
	assert.equal(
		comboFromKeyEvent({
			key: "D",
			ctrlKey: true,
			metaKey: false,
			shiftKey: false,
			altKey: false,
		}),
		"mod+d",
	);
	assert.equal(
		comboFromKeyEvent({
			key: "Control",
			ctrlKey: true,
			metaKey: false,
			shiftKey: false,
			altKey: false,
		}),
		"",
	);
	assert.equal(formatCombo("alt+mod+shift+k"), "Alt+Ctrl+Shift+K");
	assert.equal(formatCombo("space"), "Space");
});

test("a rebindable recording shortcut is listed and rebinds in place", () => {
	const unregister = registerShortcut({
		id: "test.recording.addZoom",
		keys: "z",
		bindable: true,
		description: "Add zoom at playhead",
		handler: () => {},
	});
	const listed = getRegisteredShortcuts().find(
		(s) => s.id === "test.recording.addZoom",
	);
	assert.equal(listed?.keys, "z");
	assert.equal(listed?.defaultKeys, "z");
	assert.equal(listed?.bindable, true);

	const rebound = setShortcutBinding("test.recording.addZoom", "Shift+Z");
	assert.deepEqual(rebound, { ok: true });
	assert.equal(
		getRegisteredShortcuts().find((s) => s.id === "test.recording.addZoom")
			?.keys,
		"shift+z",
	);

	const reset = setShortcutBinding("test.recording.addZoom", null);
	assert.deepEqual(reset, { ok: true });
	assert.equal(
		getRegisteredShortcuts().find((s) => s.id === "test.recording.addZoom")
			?.keys,
		"z",
	);
	unregister();
});

test("a recorded rebind survives unregister + register (remount)", () => {
	const unregister = registerShortcut({
		id: "test.recording.splitClip",
		keys: "c",
		bindable: true,
		description: "Split recording at playhead",
		handler: () => {},
	});
	setShortcutBinding("test.recording.splitClip", "mod+b");
	unregister();

	const remount = registerShortcut({
		id: "test.recording.splitClip",
		keys: "c",
		bindable: true,
		description: "Split recording at playhead",
		handler: () => {},
	});
	assert.equal(
		getRegisteredShortcuts().find((s) => s.id === "test.recording.splitClip")
			?.keys,
		"mod+b",
	);
	setShortcutBinding("test.recording.splitClip", null);
	remount();
});

test("a conflicting combo is refused and names the owner", () => {
	const a = registerShortcut({
		id: "test.recording.playPause",
		keys: "space",
		bindable: true,
		description: "Play or pause",
		handler: () => {},
	});
	const b = registerShortcut({
		id: "test.recording.deleteSelected",
		keys: "mod+d",
		bindable: true,
		description: "Delete recording clip",
		handler: () => {},
	});

	const result = setShortcutBinding(
		"test.recording.deleteSelected",
		"space",
	);
	assert.equal(result.ok, false);
	assert.equal(result.ok ? null : result.conflict?.id, "test.recording.playPause");
	assert.equal(
		getRegisteredShortcuts().find(
			(s) => s.id === "test.recording.deleteSelected",
		)?.keys,
		"mod+d",
	);
	assert.equal(findShortcutConflict("space", "test.recording.playPause"), null);

	a();
	b();
});

test("non-bindable shortcuts cannot be changed", () => {
	const unregister = registerShortcut({
		id: "test.recording.undo",
		keys: "mod+z",
		description: "Undo",
		handler: () => {},
	});
	assert.deepEqual(setShortcutBinding("test.recording.undo", "mod+u"), {
		ok: false,
	});
	unregister();
});

test("overrides persist through storage and drop malformed entries", () => {
	const storage = memoryStorage();
	writeShortcutOverrides({ "recording.addZoom": "shift+z" }, storage);
	assert.deepEqual(readShortcutOverrides(storage), {
		"recording.addZoom": "shift+z",
	});

	storage.setItem(
		"octavius.shortcuts.v1",
		JSON.stringify({
			"recording.addZoom": "Ctrl+Z",
			"recording.bad": 42,
			"recording.empty": "",
		}),
	);
	assert.deepEqual(readShortcutOverrides(storage), {
		"recording.addZoom": "mod+z",
	});

	storage.setItem("octavius.shortcuts.v1", "{not json");
	assert.deepEqual(readShortcutOverrides(storage), {});
	assert.deepEqual(readShortcutOverrides(null), {});
});
