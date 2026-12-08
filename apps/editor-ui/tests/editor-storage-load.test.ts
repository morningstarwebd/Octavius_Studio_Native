import assert from "node:assert/strict";
import { test } from "node:test";
import {
	commitPendingSave,
	loadProjectFromStorage,
	saveProjectToStorage,
	PROJECT_STORAGE_KEY,
	PROJECT_STORAGE_BACKUP_KEY,
} from "../src/features/editor/layout/editor-storage";
import { createEmptyProject, createTrack, PROJECT_SCHEMA_VERSION } from "../src/features/editor/engine/engine-core";
import type { Clip, Project } from "../src/features/editor/engine/engine-core";
import { nativeFileUrl } from "../src/features/editor/bridge/native-asset-url";

/**
 * F8: a failed save must be reported, and the load path must repair instead of
 * deleting project data (the native loader keeps everything).
 */

function memoryStorage(overrides: Partial<Storage> = {}): Storage {
	const data = new Map<string, string>();
	const base: Storage = {
		get length() { return data.size; },
		clear: () => data.clear(),
		getItem: (k) => data.get(k) ?? null,
		key: (i) => [...data.keys()][i] ?? null,
		removeItem: (k) => { data.delete(k); },
		setItem: (k, v) => { data.set(k, String(v)); },
		...overrides,
	};
	return base;
}

function withStorage<T>(impl: Storage, fn: () => T): T {
	const original = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
	Object.defineProperty(globalThis, "localStorage", { value: impl, configurable: true });
	try {
		return fn();
	} finally {
		if (original) Object.defineProperty(globalThis, "localStorage", original);
		else delete (globalThis as { localStorage?: Storage }).localStorage;
	}
}

function clip(id: string, type: Clip["type"], trackId: string, extra: Partial<Clip> = {}): Clip {
	return {
		id,
		type,
		trackId,
		name: id,
		display: { from: 0, to: 1000 },
		trim: { from: 0, to: 1000 },
		transform: {
			x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
			flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
		},
		details: {},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
		...extra,
	};
}

function projectWith(clips: Clip[], uploads: unknown[] = []): Project {
	const p = createEmptyProject();
	const track = createTrack("video");
	p.tracks[track.id] = track;
	p.sequences[p.rootSequenceId].trackIds.push(track.id);
	for (const c of clips) {
		p.clips[c.id] = c;
		track.clipIds.push(c.id);
	}
	(p as unknown as { uploads: unknown[] }).uploads = uploads;
	return p;
}

test("a failed save is reported, never silently swallowed", () => {
	const errors: unknown[] = [];
	const originalError = console.error;
	console.error = (...args: unknown[]) => { errors.push(args); };
	try {
		const storage = memoryStorage({ setItem: () => { throw new Error("quota exceeded"); } });
		const result = withStorage(storage, () => saveProjectToStorage(createEmptyProject()));
		assert.equal(result.ok, false);
		assert.equal(errors.length, 1, "the failure must be logged");
	} finally {
		console.error = originalError;
	}
});

test("a successful save stores the project and reports success", () => {
	const storage = memoryStorage();
	const result = withStorage(storage, () => saveProjectToStorage(createEmptyProject()));
	assert.deepEqual(result, { ok: true });
	assert.ok(storage.getItem(PROJECT_STORAGE_KEY));
});

test("load keeps adjustment and colormatte clips, and blob-sourced clips and uploads", () => {
	const track = createTrack("video");
	const adjustment = clip("adj", "adjustment", track.id, { details: { adjustments: {} } });
	const colormatte = clip("cm", "colormatte", track.id);
	const blobClip = clip("blob", "video", track.id, { details: { src: "blob:dead" } });
	const project = projectWith([adjustment, colormatte, blobClip], [
		{ id: "u1", objectUrl: "blob:dead", type: "video" },
		{ id: "u2", objectUrl: "", type: "adjustment" },
	]);

	const storage = memoryStorage();
	storage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project));
	const loaded = withStorage(storage, () => loadProjectFromStorage());

	for (const id of ["adj", "cm", "blob"]) {
		assert.ok(loaded.clips[id], `clip ${id} must survive loading`);
	}
	assert.equal(loaded.uploads.length, 2, "uploads must not be deleted");
});

test("load resolves a blob source to its native file URL when the asset has a path", () => {
	const track = createTrack("video");
	const c = clip("c1", "video", track.id, { assetId: "a1", details: { src: "blob:x" } });
	const project = projectWith([c], [{ id: "a1", nativePath: "/media/a.mp4", objectUrl: "blob:x" }]);

	const storage = memoryStorage();
	storage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project));
	const loaded = withStorage(storage, () => loadProjectFromStorage());

	assert.equal(loaded.clips.c1.details.src, nativeFileUrl("/media/a.mp4"));
	assert.notEqual(loaded.clips.c1.details.src, "blob:x");
});

test("unreadable stored data is preserved under the recovery key, not overwritten", () => {
	const storage = memoryStorage();
	storage.setItem(PROJECT_STORAGE_KEY, "{not valid json");
	const loaded = withStorage(storage, () => loadProjectFromStorage());
	assert.equal(Object.keys(loaded.clips).length, 0, "falls back to an empty project");
	assert.equal(storage.getItem(PROJECT_STORAGE_BACKUP_KEY), "{not valid json");
	assert.equal(storage.getItem(PROJECT_STORAGE_KEY), "{not valid json", "original is untouched");

	// A second unreadable load must not clobber the first recovery copy.
	withStorage(storage, () => loadProjectFromStorage());
	assert.equal(storage.getItem(PROJECT_STORAGE_BACKUP_KEY), "{not valid json");
});

test("an invalid display range is repaired, never deleted", () => {
	const track = createTrack("video");
	const c = clip("bad", "video", track.id, { display: { from: -5, to: 0 }, trim: { from: 0, to: 0 } });
	const project = projectWith([c]);

	const storage = memoryStorage();
	storage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project));
	const loaded = withStorage(storage, () => loadProjectFromStorage());

	const repaired = loaded.clips.bad;
	assert.ok(repaired, "the clip must survive");
	assert.equal(repaired.display.from, 0);
	assert.ok(repaired.display.to > repaired.display.from);
	assert.ok(repaired.trim.to > repaired.trim.from);
});

test("the recovery copy survives later successful and failed autosaves", () => {
	const storage = memoryStorage();
	storage.setItem(PROJECT_STORAGE_KEY, "{corrupt");
	withStorage(storage, () => loadProjectFromStorage());
	assert.equal(storage.getItem(PROJECT_STORAGE_BACKUP_KEY), "{corrupt");

	// A successful autosave replaces the live key only.
	withStorage(storage, () => saveProjectToStorage(createEmptyProject()));
	assert.equal(storage.getItem(PROJECT_STORAGE_BACKUP_KEY), "{corrupt");

	// A failed autosave must not touch the recovery copy either.
	const failing = memoryStorage({
		getItem: (k) => storage.getItem(k),
		setItem: () => { throw new Error("quota"); },
	});
	const originalError = console.error;
	console.error = () => {};
	try {
		withStorage(failing, () => saveProjectToStorage(createEmptyProject()));
	} finally {
		console.error = originalError;
	}
	assert.equal(storage.getItem(PROJECT_STORAGE_BACKUP_KEY), "{corrupt");
});

test("a pending edit is kept on a failed save and cleared only on success", () => {
	const project = createEmptyProject();
	const failed = commitPendingSave(project, () => ({ ok: false, error: new Error("quota") }));
	assert.equal(failed, project, "a failed save must not clear the pending edit");

	const saved: unknown[] = [];
	const cleared = commitPendingSave(project, (value) => {
		saved.push(value);
		return { ok: true };
	});
	assert.equal(cleared, null, "a successful save clears the pending edit");
	assert.deepEqual(saved, [project]);

	assert.equal(commitPendingSave(null, () => { throw new Error("must not save"); }), null);
});

test("legacy (version < 2) volumes are migrated to percent and the schema is upgraded", () => {
	const track = createTrack("video");
	const c = clip("c1", "video", track.id, { details: { volume: 1.5 } });

	for (const legacy of [
		{ ...projectWith([c]), version: 1 },
		// Saved before versioning existed: no version field at all.
		(() => { const p = projectWith([c]) as unknown as Record<string, unknown>; delete p.version; return p; })(),
	]) {
		const storage = memoryStorage();
		storage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(legacy));
		const loaded = withStorage(storage, () => loadProjectFromStorage());
		assert.equal(loaded.clips.c1.details.volume, 150, "the 0-2 multiplier becomes percent");
		assert.equal(loaded.version, PROJECT_SCHEMA_VERSION, "the migrated project carries the current schema");
	}
});

test("version-2 volumes are never reinterpreted", () => {
	const track = createTrack("video");
	const c = clip("c1", "video", track.id, { details: { volume: 1.5 } });
	const project = { ...projectWith([c]), version: 2 };

	const storage = memoryStorage();
	storage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project));
	const loaded = withStorage(storage, () => loadProjectFromStorage());

	assert.equal(loaded.clips.c1.details.volume, 1.5, "1.5% stays 1.5%, never 150%");
});
