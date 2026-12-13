import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

import { createEditorDispatcher } from "../src/features/editor/bridge/dispatch-facade";
import { createEmptyProject, reducer, type EditorCommand } from "../src/features/editor/engine/engine-core";
import { clearAll, setCanvas, setFps } from "../src/features/editor/engine/commands";
import { loadProjectFromStorage, PROJECT_STORAGE_KEY, saveProjectToStorage } from "../src/features/editor/layout/editor-storage";
import { NewProjectDialog } from "../src/features/editor/menu-adoption/dialogs";
import { acceptProjectName } from "../src/features/editor/project-name-action";
import { ProjectNameLabel } from "../src/features/editor/project-name-label";

function withMemoryStorage<T>(run: (storage: Storage) => T): T {
	const data = new Map<string, string>();
	const storage: Storage = {
		get length() { return data.size; },
		clear: () => data.clear(),
		getItem: (key) => data.get(key) ?? null,
		key: (index) => [...data.keys()][index] ?? null,
		removeItem: (key) => { data.delete(key); },
		setItem: (key, value) => { data.set(key, String(value)); },
	};
	const original = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
	Object.defineProperty(globalThis, "localStorage", { configurable: true, value: storage });
	try { return run(storage); }
	finally {
		if (original) Object.defineProperty(globalThis, "localStorage", original);
		else delete (globalThis as { localStorage?: Storage }).localStorage;
	}
}

test("accepted names update the project and mirror one trimmed native command", async () => {
	let project = createEmptyProject();
	const native: EditorCommand[] = [];
	let pending: Promise<boolean | null> | null = null;
	const dispatch = createEditorDispatcher(
		(command) => { project = reducer(project, command); },
		{
			isShell: () => true,
			isAuthority: () => false,
			router: { dispatch: async (command) => { native.push(command); return true; } },
			reportError: () => undefined,
		},
	);
	const send = (command: EditorCommand) => { pending = dispatch(command); };

	assert.equal(acceptProjectName("  Customer Cut  ", send), true);
	assert.equal(project.name, "Customer Cut");
	assert.equal(await pending, true);
	assert.equal(native.length, 1);
	assert.deepEqual(native[0], { type: "SET_PROJECT_NAME", payload: { name: "Customer Cut" } });

	assert.equal(acceptProjectName(" \t ", send), false);
	assert.equal(project.name, "Customer Cut");
	assert.equal(native.length, 1, "invalid names must not reach native state");
});

test("new project and settings names survive autosave, reload and a second rename", () => {
	withMemoryStorage((storage) => {
		let project = createEmptyProject();
		const dispatch = (command: EditorCommand) => { project = reducer(project, command); };
		dispatch(clearAll());
		dispatch(setCanvas(1280, 720));
		dispatch(setFps(25));
		assert.equal(acceptProjectName("  First Cut  ", dispatch), true);
		assert.equal(project.name, "First Cut");
		assert.equal(project.sequences[project.rootSequenceId].canvas.width, 1280);
		assert.deepEqual(saveProjectToStorage(project), { ok: true });
		assert.equal(JSON.parse(storage.getItem(PROJECT_STORAGE_KEY) ?? "{}").name, "First Cut");

		project = loadProjectFromStorage();
		assert.equal(project.name, "First Cut");
		assert.equal(acceptProjectName("Second Cut", dispatch), true);
		assert.deepEqual(saveProjectToStorage(project), { ok: true });
		project = loadProjectFromStorage();
		assert.equal(project.name, "Second Cut");
		assert.equal(JSON.parse(storage.getItem(PROJECT_STORAGE_KEY) ?? "{}").name, "Second Cut");
	});
});

test("Navbar label renders the canonical name passed from project state", () => {
	const project = reducer(createEmptyProject(), { type: "SET_PROJECT_NAME", payload: { name: "Daily Review" } });
	const html = renderToStaticMarkup(createElement(ProjectNameLabel, { name: project.name }));
	assert.match(html, /data-project-name=""/);
	assert.match(html, /Daily Review/);
	assert.doesNotMatch(html, /Untitled video/);
});

test("project settings rejects a whitespace-only name before confirmation", () => {
	// D3-ROUTE: the legacy adoption ProjectSettingsDialog was retired; the
	// canonical settings dialog (name-only editor) carries the same guard.
	// Radix portals do not render under renderToStaticMarkup, so pin the
	// guard at source level (same style as menu-adoption wiring tests).
	const canonical = readFileSync(join(import.meta.dirname, "../src/features/editor/settings/project-settings-dialog.tsx"), "utf8");
	assert.match(canonical, /Project name cannot be empty/);
	assert.match(canonical, /disabled=\{Boolean\(nameError\)\}/);
	assert.match(canonical, /if \(nameError\) return;/);
	const newHtml = renderToStaticMarkup(createElement(NewProjectDialog, {
		kind: "project", onClose: () => undefined, onConfirm: () => undefined,
	}));
	assert.match(newHtml, /Untitled Project/);
});
