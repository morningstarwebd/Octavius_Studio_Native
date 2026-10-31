/**
 * Contract tests for preview matte staging.
 *
 * The native Program Monitor resolves mattes from `<assets>/mattes/<set>/vN`,
 * never from IndexedDB, so a pass that puts frames there is the difference
 * between "the cutout is visible" and "the cutout is invisible / the frame
 * fails". These tests hold that pass to its rules: it delivers, it does not
 * edit the project, it says so when it cannot help, and it never re-serves a
 * published version whose frames have since changed.
 */
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import {
	getMattePreviewStatus,
	previewWindowFrom,
	resetMattePreviewStager,
	runMattePreviewPass,
	noteMatteContentChanged,
	type MattePreviewDeps,
} from "../src/features/editor/rotoscope/bridge/matte-preview-stager";
import type { MatteClipEntry } from "../src/features/editor/rotoscope/bridge/matte-stage-client";
import type { Clip } from "../src/features/editor/engine/engine-core";
import type { MatteSetMeta } from "../src/features/editor/rotoscope/bridge/matte-plan";

const META: MatteSetMeta = {
	setId: "set-a",
	version: 1,
	fps: 10,
	totalFrames: 100,
	width: 64,
	height: 36,
};

function canonicalClip(id = "clip-a", setId = "set-a"): Clip {
	return {
		id,
		trackId: "track-1",
		src: "source.mp4",
		display: { from: 0, to: 1000 },
		trim: { from: 0, to: 1000 },
		details: {
			masks: {
				masks: [{ id: `matte-${setId}`, type: "matte", matteSetId: setId, matteVersion: 1 }],
				activeMaskId: null,
			},
		},
	} as unknown as Clip;
}

/** A matte entry whose mask still carries `enabled` — the browser paints it, native does not. */
function browserOnlyClip(id = "clip-b", setId = "set-b"): Clip {
	const clip = canonicalClip(id, setId);
	(clip.details as { masks: { masks: Record<string, unknown>[] } }).masks.masks[0].enabled = true;
	return clip;
}

function entry(clip: Clip, setId = "set-a", version = 1): MatteClipEntry {
	return { clip, setId, version };
}

interface Harness extends MattePreviewDeps {
	staged: string[];
	synced: boolean[];
	aborted: string[];
	refreshed: number;
}

function harness(opts: {
	entries?: MatteClipEntry[];
	onStage?: (setId: string, open: Set<string>) => void;
	isShell?: boolean;
	syncInstalled?: boolean;
	projectId?: string;
} = {}): Harness {
	const entries = opts.entries ?? [];
	const deps: Harness = {
		isShell: () => opts.isShell ?? true,
		collect: () => entries,
		loadMeta: async (e) => ({ ...META, setId: e.setId, version: e.version }),
		stage: async (plan, open) => {
			deps.staged.push(plan.setId);
			opts.onStage?.(plan.setId, open);
			return { setId: plan.setId, version: plan.version, frameCount: plan.requests.length };
		},
		abortSession: async (id) => {
			deps.aborted.push(id);
			return true;
		},
		sync: async (force) => {
			deps.synced.push(force);
			return opts.syncInstalled ?? true;
		},
		refreshPreview: () => {
			deps.refreshed += 1;
		},
		projectId: () => opts.projectId ?? "p1",
		window: () => ({ startFrame: 0, totalFrames: 4, fps: 10 }),
		staged: [],
		synced: [],
		aborted: [],
		refreshed: 0,
	};
	return deps;
}

test("outside the desktop shell the pass does nothing at all", async () => {
	resetMattePreviewStager();
	const deps = harness({ entries: [entry(canonicalClip())], isShell: false });
	const status = await runMattePreviewPass("hydrate", deps);
	assert.equal(status.state, "idle");
	assert.deepEqual(deps.staged, []);
	assert.deepEqual(deps.synced, []);
});

test("delivers each referenced set once and re-seats the preview with force", async () => {
	resetMattePreviewStager();
	const deps = harness({
		entries: [
			entry(canonicalClip("clip-a", "set-a"), "set-a"),
			entry(canonicalClip("clip-b", "set-b"), "set-b"),
		],
	});
	const status = await runMattePreviewPass("rotoscope-apply", deps);
	assert.equal(status.state, "staged");
	assert.equal(status.sets, 2);
	assert.equal(status.frames, 8);
	assert.deepEqual(deps.staged.sort(), ["set-a", "set-b"]);
	assert.deepEqual(deps.synced, [true]);
});

test("a second pass with the same timings stages nothing and syncs without force", async () => {
	resetMattePreviewStager();
	const entries = [entry(canonicalClip())];
	const first = harness({ entries });
	await runMattePreviewPass("hydrate", first);
	const second = harness({ entries });
	const status = await runMattePreviewPass("revision", second);
	assert.deepEqual(second.staged, []);
	assert.deepEqual(second.synced, [false]);
	assert.equal(status.sets, 0);
	assert.equal(status.state, "staged");
});

test("a clip with no canonical native mask blocks its set and is reported, not rewritten", async () => {
	resetMattePreviewStager();
	const deps = harness({
		entries: [
			entry(canonicalClip("clip-a", "set-a")),
			entry(browserOnlyClip("clip-b", "set-b"), "set-b"),
		],
	});
	const status = await runMattePreviewPass("hydrate", deps);
	assert.equal(status.state, "failed");
	assert.deepEqual(deps.staged, ["set-a"]);
	assert.match(status.message ?? "", /clip 'clip-b'/);
	assert.match(status.message ?? "", /re-apply the rotoscope/);
});

test("a matte corrected after its version was published is reported, never re-staged", async () => {
	resetMattePreviewStager();
	const entries = [entry(canonicalClip())];
	await runMattePreviewPass("rotoscope-run", harness({ entries }));
	noteMatteContentChanged("set-a");
	const deps = harness({ entries });
	const status = await runMattePreviewPass("matte-corrected", deps);
	assert.equal(status.state, "failed");
	assert.deepEqual(deps.staged, []);
	assert.match(status.message ?? "", /corrected after it was published/);
});

test("a correction published as a new revision restages instead of re-serving v1", async () => {
	resetMattePreviewStager();
	await runMattePreviewPass("rotoscope-run", harness({ entries: [entry(canonicalClip())] }));
	const corrected = canonicalClip();
	(corrected.details as { masks: { masks: Record<string, unknown>[] } }).masks.masks[0].matteVersion = 2;
	const deps = harness({ entries: [entry(corrected, "set-a", 2)] });
	const status = await runMattePreviewPass("matte-corrected", deps);
	assert.equal(status.state, "staged");
	assert.deepEqual(deps.staged, ["set-a"]);
	assert.deepEqual(deps.synced, [true]);
});

test("a pass that lands files asks the monitor for one fresh frame", async () => {
	resetMattePreviewStager();
	const deps = harness({ entries: [entry(canonicalClip())] });
	await runMattePreviewPass("rotoscope-apply", deps);
	assert.equal(deps.refreshed, 1, "the monitor holds pixels from before the matte existed");
});

test("a pass that changed nothing does not repaint the monitor", async () => {
	resetMattePreviewStager();
	const entries = [entry(canonicalClip())];
	await runMattePreviewPass("hydrate", harness({ entries }));
	const deps = harness({ entries, syncInstalled: false });
	await runMattePreviewPass("revision", deps);
	assert.equal(deps.refreshed, 0);
});

test("published sets never accept base-generation writes", () => {
	assert.match(
		source("../src/features/editor/rotoscope/browser/matte-store.ts"),
		/already published revision/,
		"upsertMatteFrame must refuse once the set has a revision",
	);
	assert.match(
		source("../src/features/editor/panels/rotoscope/rotoscope-panel.tsx"),
		/publishFrameRevision\(alpha, "ready", "auto", head\)/,
		"a post-publication auto-mask must publish a revision, not touch v1",
	);
});

test("preview requests are gated until the staging pass settles", () => {
	const stager = source("../src/features/editor/rotoscope/bridge/matte-preview-stager.ts");
	assert.match(
		stager,
		/markMatteStagingPending\(true\)/,
		"the gate closes at schedule time, not after the debounce",
	);
	assert.match(stager, /markMatteStagingPending\(false\)/, "and reopens when the pass settles");
	assert.match(
		source("../src/features/editor/player/native-preview-scrub.ts"),
		/isMatteStagingPending/,
		"the on-demand preview path consults the gate",
	);
});

test("switching to a copied project re-delivers into its own asset directory", async () => {
	resetMattePreviewStager();
	const entries = [entry(canonicalClip())];
	await runMattePreviewPass("hydrate", harness({ entries, projectId: "project-a" }));
	// Same clip ids, same set, same revision — only the project changed, and
	// matte files live under the open project's assets dir.
	const deps = harness({ entries, projectId: "project-b" });
	await runMattePreviewPass("hydrate", deps);
	assert.deepEqual(deps.staged, ["set-a"]);
});

test("a timing change re-plans the set — the renderer asks for different timestamps", async () => {
	resetMattePreviewStager();
	const clip = canonicalClip();
	await runMattePreviewPass("hydrate", harness({ entries: [entry(clip)] }));
	const trimmed = { ...clip, trim: { from: 250, to: 1000 } };
	const deps = harness({ entries: [entry(trimmed)] });
	const status = await runMattePreviewPass("revision", deps);
	assert.deepEqual(deps.staged, ["set-a"]);
	assert.equal(status.state, "staged");
});

test("a staging failure is recorded, not thrown, and its session is aborted", async () => {
	resetMattePreviewStager();
	const deps = harness({
		entries: [entry(canonicalClip())],
		onStage: (_setId, open) => {
			open.add("staging-1");
			throw new Error("matte staging is unavailable");
		},
	});
	const status = await runMattePreviewPass("hydrate", deps);
	assert.equal(status.state, "failed");
	assert.match(status.message ?? "", /matte staging is unavailable/);
	assert.deepEqual(deps.aborted, ["staging-1"]);
	assert.equal(getMattePreviewStatus().state, "failed");
});

test("previewWindowFrom covers the whole timeline, not the selection", () => {
	const window = previewWindowFrom({
		rootSequenceId: "seq",
		sequences: { seq: { fps: 25, duration: 1200 } },
		clips: {
			a: { display: { to: 480 } },
			b: { display: { to: 4200 } },
		},
	});
	assert.deepEqual(window, { startFrame: 0, totalFrames: 105, fps: 25 });
});

test("previewWindowFrom falls back to the sequence duration and 30fps", () => {
	assert.deepEqual(previewWindowFrom({ durationless: true } as never), {
		startFrame: 0,
		totalFrames: 0,
		fps: 30,
	});
	assert.deepEqual(
		previewWindowFrom({ rootSequenceId: "seq", sequences: { seq: { duration: 1000 } } }),
		{ startFrame: 0, totalFrames: 30, fps: 30 },
	);
});

function source(path: string): string {
	return readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8");
}

test("the preview pass never mutates the project", () => {
	const body = source("../src/features/editor/rotoscope/bridge/matte-preview-stager.ts");
	assert.ok(!/dispatchEditorCommand\(/.test(body), "a background pass must not dispatch edits");
	assert.ok(!/from "\.\.\/\.\.\/engine\/commands"/.test(body), "no engine command writers");
});

test("every path that changes mattes or timing schedules a pass", () => {
	const hydrate = source("../src/features/editor/bridge/native-authority-hydrate.ts");
	const apply = source("../src/features/editor/rotoscope/integration.ts");
	const panel = source("../src/features/editor/panels/rotoscope/rotoscope-panel.tsx");
	const editor = source("../src/features/editor/editor.tsx");
	for (const [name, body] of [
		["native-authority-hydrate.ts", hydrate],
		["rotoscope/integration.ts", apply],
		["rotoscope-panel.tsx", panel],
		["editor.tsx", editor],
	] as const) {
		assert.match(body, /scheduleMattePreviewStage/, `${name} must trigger preview staging`);
	}
	assert.match(panel, /noteMatteContentChanged/, "corrections must mark the set dirty");
});

test("export staging reuses the same delivery primitives", () => {
	const download = source("../src/features/editor/store/use-download-state.ts");
	assert.match(download, /createMatteStager/, "export keeps its own windowed stager");
	assert.match(
		source("../src/features/editor/rotoscope/bridge/matte-stage-client.ts"),
		/export async function stageMatteSetPlan/,
		"preview and export must share one begin/append/finish path",
	);
});
