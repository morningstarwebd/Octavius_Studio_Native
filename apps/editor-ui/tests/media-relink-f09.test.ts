/**
 * media-relink-f09.test.ts — F-09 user-facing media relinking.
 *
 * Covers the authoritative state transition (bridge/media-reconciliation.ts
 * relinkUploadMedia / findMissingUploads) over the real engine store:
 * probe-gated replacement, identity preservation, clip re-pointing, and
 * no-partial-update guarantees on failure. Dispatch is the real local
 * reducer behind a programmable outcome (facade semantics: local leg applies,
 * native outcome decides).
 *
 * Run: node --import tsx --test tests/media-relink-f09.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";

import {
	findMissingUploads,
	relinkUploadMedia,
} from "../src/features/editor/bridge/media-reconciliation";
import type { NativeMediaClient } from "../src/features/editor/bridge/native-media-client";
import {
	addClip,
	addMediaAsset,
	addTrack,
	addUpload,
} from "../src/features/editor/engine/commands";
import {
	createTrack,
	engineStore,
} from "../src/features/editor/engine/engine-core";

const ASSETS_DIR =
	"C:\\Users\\jishu\\AppData\\Roaming\\studio.octavius.editor\\projects\\project-p1\\assets";
const OLD_DIR = "C:\\Users\\jishu\\Videos\\old-folder";
const NEW_DIR = "C:\\Users\\jishu\\Videos\\new-folder";

interface FakeClientOpts {
	probeErrorFor?: (path: string) => boolean;
	importImpl?: (path: string) => Promise<unknown>;
}

function fakeClient(opts: FakeClientOpts = {}) {
	const probes: string[] = [];
	const imports: string[] = [];
	const client = {
		probeMedia: async (path: string) => {
			probes.push(path);
			if (opts.probeErrorFor?.(path)) {
				return { path, kind: "video", error: "no such file", duration_ms: null, width: null, height: null, fps: null, sample_rate: null, channels: null, hash: null, size_bytes: 0, mime: "video/mp4" };
			}
			return { path, kind: "video", error: null, duration_ms: 5000, width: 1920, height: 1080, fps: 30, sample_rate: null, channels: null, hash: "abc", size_bytes: 1234, mime: "video/mp4" };
		},
		importMedia: async (path: string) => {
			imports.push(path);
			if (opts.importImpl) return opts.importImpl(path);
			return {
				id: "import-fresh-uuid",
				name: "replacement.mp4",
				source_name: "replacement.mp4",
				kind: "video",
				duration_ms: 5000,
				width: 1920,
				height: 1080,
				fps: 30,
				path: `${ASSETS_DIR}\\stored-replacement.mp4`,
				size_bytes: 9999,
				mime: "video/mp4",
				storage_mode: "managed",
				content_hash: "def456",
			};
		},
	} as unknown as NativeMediaClient;
	return { client, probes, imports };
}

/** Facade-shaped dispatch: apply locally, then report the programmed outcome. */
function fakeDispatch(outcome: boolean = true) {
	const seen: string[] = [];
	const dispatch = async (command: { type: string }) => {
		seen.push(command.type);
		engineStore.dispatch(command as never);
		return outcome;
	};
	return { dispatch, seen };
}

function seedRowAndClip(prefix: string) {
	const rowId = `${prefix}-row`;
	const oldPath = `${OLD_DIR}\\${prefix}.mp4`;
	const oldUrl = `http://asset.localhost/C%3A%5CUsers%5Cjishu%5CVideos%5Cold-folder%5C${prefix}.mp4`;
	engineStore.dispatch(
		addUpload({
			id: rowId,
			fileName: `${prefix}.mp4`,
			objectUrl: oldUrl,
			nativePath: oldPath,
			type: "video",
			status: "completed",
			progress: 100,
			createdAt: Date.now(),
			fileSize: 111,
			contentType: "video/mp4",
			filePath: oldPath,
		} as never),
	);
	engineStore.dispatch(
		addMediaAsset({
			id: rowId,
			name: `${prefix}.mp4`,
			kind: "video",
			nativePath: oldPath,
		} as never),
	);
	const track = createTrack("video", { name: `V-${prefix}` });
	engineStore.dispatch(addTrack(track));
	const clipId = `${prefix}-clip`;
	engineStore.dispatch(
		addClip(
			{
				id: clipId,
				type: "video",
				trackId: track.id,
				assetId: rowId,
				name: `${prefix}.mp4`,
				display: { from: 1000, to: 4000 },
				trim: { from: 500, to: 3500 },
				details: { src: oldUrl, nativePath: oldPath },
			} as never,
			track.id,
		),
	);
	return { rowId, clipId, oldPath, oldUrl };
}

function rowOf(id: string) {
	return engineStore.getState().uploads.find((u) => u.id === id);
}
function assetOf(id: string) {
	return (engineStore.getState().mediaAssets ?? []).find((a) => a.id === id);
}
function clipOf(id: string) {
	return engineStore.getState().clips[id];
}

test("F-09 findMissingUploads flags only unresolvable stored paths", async () => {
	const { rowId, oldPath } = seedRowAndClip("f09-missing");
	// A web-blob row has no filesystem path and must never be flagged.
	engineStore.dispatch(addUpload({
		id: "f09-blob-row", fileName: "blob.mp4", objectUrl: "blob:http://localhost/xyz",
		nativePath: null, type: "video", status: "completed", progress: 100, createdAt: Date.now(),
	} as never));

	const { client } = fakeClient({
		probeErrorFor: (p) => p === oldPath,
	});
	const missing = await findMissingUploads(client);
	assert.deepEqual(missing, [rowId]);
});

test("F-09 successful relink preserves identity and re-points clips", async () => {
	const { rowId, clipId, oldPath } = seedRowAndClip("f09-ok");
	const { client, probes, imports } = fakeClient();
	const { dispatch, seen } = fakeDispatch(true);
	const replacement = `${NEW_DIR}\\f09-ok.mp4`;

	const outcome = await relinkUploadMedia(rowId, replacement, { client, dispatch: dispatch as never });

	assert.equal(outcome.ok, true, JSON.stringify(outcome));
	assert.equal(outcome.relinkedClips, 1);
	assert.deepEqual(probes, [replacement], "replacement probed first");
	assert.deepEqual(imports, [replacement]);
	assert.ok(
		seen.includes("UPDATE_UPLOAD") && seen.includes("ADD_MEDIA_ASSET") && seen.includes("UPDATE_CLIP"),
		`dispatched: ${seen.join(",")}`,
	);

	const stored = `${ASSETS_DIR}\\stored-replacement.mp4`;
	assert.equal(rowOf(rowId)?.nativePath, stored);
	const assets = (engineStore.getState().mediaAssets ?? []).filter((a) => a.id === rowId);
	assert.equal(assets.length, 1, "exactly one registry entry under the row id");
	assert.equal(assets[0].nativePath, stored);
	assert.equal(assets[0].name, "replacement.mp4", "metadata re-resolved from replacement");

	const clip = clipOf(clipId);
	assert.equal(clip?.assetId, rowId, "clip identity/reference intact");
	assert.equal(clip?.details?.nativePath, stored);
	assert.ok(String(clip?.details?.src).includes("stored-replacement.mp4"));
	assert.deepEqual(clip?.display, { from: 1000, to: 4000 }, "timeline placement untouched");
	assert.deepEqual(clip?.trim, { from: 500, to: 3500 }, "trim untouched");
	assert.notEqual(oldPath, stored);
});

test("F-09 invalid replacement is rejected before any dispatch (no partial state)", async () => {
	const { rowId, clipId } = seedRowAndClip("f09-invalid");
	const before = JSON.stringify({
		row: rowOf(rowId), asset: assetOf(rowId), clip: clipOf(clipId),
	});
	const { client, imports } = fakeClient({ probeErrorFor: () => true });
	const { dispatch, seen } = fakeDispatch(true);

	const outcome = await relinkUploadMedia(rowId, `${NEW_DIR}\\nope.mp4`, { client, dispatch: dispatch as never });

	assert.equal(outcome.ok, false);
	assert.match(outcome.reason ?? "", /probe-error/);
	assert.deepEqual(imports, [], "import never attempted for an unprobeable replacement");
	assert.deepEqual(seen, [], "zero project dispatches on failure");
	const after = JSON.stringify({ row: rowOf(rowId), asset: assetOf(rowId), clip: clipOf(clipId) });
	assert.equal(after, before, "project state byte-identical after failed relink");
});

test("F-09 import failure leaves project state untouched", async () => {
	const { rowId, clipId } = seedRowAndClip("f09-importfail");
	const before = JSON.stringify({ row: rowOf(rowId), clip: clipOf(clipId) });
	const { client } = fakeClient({
		importImpl: async () => {
			throw new Error("decode failed");
		},
	});
	const { dispatch, seen } = fakeDispatch(true);

	const outcome = await relinkUploadMedia(rowId, `${NEW_DIR}\\f09-importfail.mp4`, { client, dispatch: dispatch as never });

	assert.equal(outcome.ok, false);
	assert.match(outcome.reason ?? "", /import-error/);
	assert.deepEqual(seen, [], "no dispatch when import fails");
	assert.equal(JSON.stringify({ row: rowOf(rowId), clip: clipOf(clipId) }), before);
});

test("F-09 native false on the row update stops before clip re-pointing", async () => {
	const { rowId, clipId, oldPath } = seedRowAndClip("f09-rowfalse");
	const { client } = fakeClient();
	const { dispatch } = fakeDispatch(false);

	const outcome = await relinkUploadMedia(rowId, `${NEW_DIR}\\f09-rowfalse.mp4`, { client, dispatch: dispatch as never });

	assert.equal(outcome.ok, false);
	assert.equal(outcome.reason, "native-dispatch-rejected");
	assert.equal(outcome.relinkedClips, 0);
	assert.equal(
		(clipOf(clipId)?.details as Record<string, unknown>)?.nativePath,
		oldPath,
		"clip still names the old path — no partial re-point",
	);
});

test("F-09 relinking one missing asset never modifies another", async () => {
	const a = seedRowAndClip("f09-multi-a");
	const b = seedRowAndClip("f09-multi-b");
	const bBefore = JSON.stringify({ row: rowOf(b.rowId), asset: assetOf(b.rowId), clip: clipOf(b.clipId) });
	const { client } = fakeClient();
	const { dispatch } = fakeDispatch(true);

	const outcome = await relinkUploadMedia(a.rowId, `${NEW_DIR}\\f09-multi-a.mp4`, { client, dispatch: dispatch as never });

	assert.equal(outcome.ok, true);
	const bAfter = JSON.stringify({ row: rowOf(b.rowId), asset: assetOf(b.rowId), clip: clipOf(b.clipId) });
	assert.equal(bAfter, bBefore, "the other missing asset is byte-identical");
});

test("F-09 unknown upload id fails without probing or dispatching", async () => {
	const { client, probes } = fakeClient();
	const outcome = await relinkUploadMedia("f09-no-such-row", `${NEW_DIR}\\x.mp4`, {
		client,
		dispatch: (async () => true) as never,
	});
	assert.equal(outcome.ok, false);
	assert.equal(outcome.reason, "upload-not-found");
	assert.deepEqual(probes, []);
});
