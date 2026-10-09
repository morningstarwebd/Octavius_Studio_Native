/**
 * tests/native-media-client-contract.test.ts
 *
 * Native media client contract (plan V2 Phase 7: native ingest API surface).
 *
 * THE CONTRACT:
 *   - pickMedia/probeMedia/importMedia/getMedia/extractThumbnail issue the
 *     literals `octavius_pick_media`, `octavius_probe_media`,
 *     `octavius_import_media`, `octavius_get_media`, `octavius_extract_thumbnail`
 *     with camelCase args (path/assetId/timeMs/outDir);
 *   - probe failures arrive as data (ProbeResult.error), not throws — a
 *     corrupt file is a product outcome, not an IPC fault;
 *   - off-shell every leg resolves null and issues nothing.
 *   - SCOPE NOTE (landed): the native-only cutover is complete. Every byte that
 *     enters the editor goes through this client (`ingestBlob*` for webview
 *     files, `importMedia` for dialog-picked paths); the retired browser
 *     pipeline minted `blob:` rows that no longer exist.
 *
 * TDD: written BEFORE the client exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-media-client-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeMediaClient,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-media-client";

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

function recordingInvoke(calls: Call[], result: unknown = null): NativeInvoke {
	return <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve(result as unknown as T);
	};
}

test("pickMedia issues the literal with no arguments", async () => {
	const calls: Call[] = [];
	const client = createNativeMediaClient(recordingInvoke(calls, "/v/clip.mp4"));

	assert.equal(await client.pickMedia(), "/v/clip.mp4");
	assert.deepEqual(calls, [{ command: "octavius_pick_media", args: undefined }]);
});

test("probeMedia sends camelCase path and returns the wire result verbatim", async () => {
	const calls: Call[] = [];
	const probe = { path: "/v/clip.mp4", kind: "video", duration_ms: 5000, error: null };
	const client = createNativeMediaClient(recordingInvoke(calls, probe));

	assert.deepEqual(await client.probeMedia("/v/clip.mp4"), probe);
	assert.deepEqual(calls, [{ command: "octavius_probe_media", args: { path: "/v/clip.mp4" } }]);
	assert.ok(
		!("file_path" in (calls[0].args ?? {})),
		"snake_case would be dropped by Tauri's argument binding",
	);
});

test("importMedia sends camelCase path", async () => {
	const calls: Call[] = [];
	const imported = { id: "a1", name: "clip.mp4", kind: "video" };
	const client = createNativeMediaClient(recordingInvoke(calls, imported));

	assert.deepEqual(await client.importMedia("/v/clip.mp4"), imported);
	assert.deepEqual(calls, [{ command: "octavius_import_media", args: { path: "/v/clip.mp4" } }]);
});

test("getMedia issues the literal with no arguments", async () => {
	const calls: Call[] = [];
	const client = createNativeMediaClient(recordingInvoke(calls, []));

	assert.deepEqual(await client.getMedia(), []);
	assert.deepEqual(calls, [{ command: "octavius_get_media", args: undefined }]);
});

test("extractThumbnail sends camelCase assetId/timeMs/outDir", async () => {
	const calls: Call[] = [];
	const client = createNativeMediaClient(recordingInvoke(calls, "/tmp/a1_1000.png"));

	assert.equal(await client.extractThumbnail("a1", 1000, "/tmp"), "/tmp/a1_1000.png");
	assert.deepEqual(calls, [
		{
			command: "octavius_extract_thumbnail",
			args: { assetId: "a1", timeMs: 1000, outDir: "/tmp" },
		},
	]);
});

test("off-shell every leg resolves null and issues nothing", async () => {
	const calls: Call[] = [];
	const client = createNativeMediaClient(() => null);

	assert.equal(await client.pickMedia(), null);
	assert.equal(await client.probeMedia("/v/x.mp4"), null);
	assert.equal(await client.importMedia("/v/x.mp4"), null);
	assert.equal(await client.getMedia(), null);
	assert.equal(await client.extractThumbnail("a", 0, "/tmp"), null);
	assert.equal(calls.length, 0);
});
