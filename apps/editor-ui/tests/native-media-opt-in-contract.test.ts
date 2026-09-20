/**
 * tests/native-media-opt-in-contract.test.ts
 *
 * M1 one-surface opt-in contract (plan V2 Phase 7): the Project Media panel
 * offers a native pick → probe → import path behind an explicit toggle. The
 * blob+OPFS pipeline stays the default; this path never reroutes it.
 *
 * THE CONTRACT:
 *   - cancel at the picker resolves `{ ok: false, cancelled: true }` and
 *     imports nothing;
 *   - a probe `error` aborts before import (corrupt files are product
 *     outcomes, surfaced with the probe message);
 *   - success imports once and registers one bin row carrying `nativePath`
 *     plus probe metadata (duration/dimensions/kind);
 *   - the toggle persists through the injected storage (localStorage outside
 *     tests).
 *
 * TDD: written BEFORE the opt-in module exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-media-opt-in-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeMediaOptIn,
	type MediaOptInDeps,
	type BinRow,
} from "../src/features/editor/bridge/native-media-opt-in";

function storage(initial: Record<string, string> = {}) {
	const map = new Map(Object.entries(initial));
	return {
		getItem: (k: string) => map.get(k) ?? null,
		setItem: (k: string, v: string) => {
			map.set(k, v);
		},
	};
}

function baseDeps(overrides: Partial<MediaOptInDeps> = {}): MediaOptInDeps {
	return {
		storage: storage(),
		pickMedia: () => Promise.resolve("/v/clip.mp4"),
		probeMedia: () =>
			Promise.resolve({
				path: "/v/clip.mp4",
				kind: "video",
				duration_ms: 5000,
				width: 1920,
				height: 1080,
				fps: 30,
				sample_rate: null,
				channels: null,
				hash: "abc",
				error: null,
			}),
		importMedia: () =>
			Promise.resolve({ id: "m1", name: "clip.mp4", kind: "video" }),
		addBinRow: (_row: BinRow) => {},
		...overrides,
	};
}

test("picker cancel imports nothing", async () => {
	let imported = 0;
	const optIn = createNativeMediaOptIn(
		baseDeps({ pickMedia: () => Promise.resolve(null), importMedia: () => {
			imported += 1;
			return Promise.resolve({ id: "x", name: "x", kind: "video" });
		} }),
	);
	const result = await optIn.importViaNative();
	assert.deepEqual(result, { ok: false, cancelled: true });
	assert.equal(imported, 0);
});

test("probe error aborts before import with the probe message", async () => {
	let imported = 0;
	const optIn = createNativeMediaOptIn(
		baseDeps({
			probeMedia: () =>
				Promise.resolve({
					path: "/v/bad.mp4",
					kind: "video",
					duration_ms: null,
					width: null,
					height: null,
					fps: null,
					sample_rate: null,
					channels: null,
					hash: null,
					error: "moov atom missing",
				}),
			importMedia: () => {
				imported += 1;
				return Promise.resolve({ id: "x", name: "x", kind: "video" });
			},
		}),
	);
	const result = await optIn.importViaNative();
	assert.equal(result.ok, false);
	assert.match(result.error ?? "", /moov atom missing/);
	assert.equal(imported, 0);
});

test("success imports once and registers a nativePath bin row", async () => {
	const rows: BinRow[] = [];
	const optIn = createNativeMediaOptIn(baseDeps({ addBinRow: (r) => rows.push(r) }));
	const result = await optIn.importViaNative();
	assert.equal(result.ok, true);
	assert.equal(rows.length, 1);
	assert.equal(rows[0].nativePath, "/v/clip.mp4");
	assert.equal(rows[0].duration, 5);
	assert.equal(rows[0].width, 1920);
	assert.equal(rows[0].height, 1080);
});

test("the toggle persists through storage", () => {
	const store = storage();
	const optIn = createNativeMediaOptIn(baseDeps({ storage: store }));
	assert.equal(optIn.isOptedIn(), false);
	optIn.setOptedIn(true);
	assert.equal(optIn.isOptedIn(), true);
	assert.equal(store.getItem("octavius.nativeMediaOptIn"), "1");
	optIn.setOptedIn(false);
	assert.equal(optIn.isOptedIn(), false);
});
