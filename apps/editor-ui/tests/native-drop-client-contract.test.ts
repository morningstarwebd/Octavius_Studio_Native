/**
 * tests/native-drop-client-contract.test.ts
 *
 * Contract tests for the native MEDIA-DROP surface (Fix 1, ledger §10.5 /
 * I.1 / I.10.2).
 *
 * WHAT THESE PROVE
 * ----------------
 *   - the drop intent reaches the wire under the argument NAME Tauri expects
 *     (`intent`, camelCase — Tauri renames command args by default), and the
 *     camelCase INTENT KEYS are the ones the Rust `DropIntent`
 *     (`#[serde(rename_all = "camelCase")]`) deserializes;
 *   - outside the Tauri shell nothing is issued and the caller gets
 *     `{ applied: false }`, so the web editor's behaviour is untouched;
 *   - the command string stays a visible LITERAL in the source, so the
 *     bridge-wiring gate (verify/bridge-wiring-gate.mjs) can still see the
 *     surface;
 *   - a REJECTED drop is a successful call (`success: false`) and not an
 *     error — the distinction matters because the native side returns product
 *     validation, not an IPC fault;
 *   - a thrown IPC failure never escapes as an unhandled rejection from a
 *     pointer event;
 *   - `timeline.tsx` actually calls this client on its media-drop path, and
 *     does so for BOTH the video (audio-extraction) and generic branches.
 *
 * RUN: node --import tsx --test tests/native-drop-client-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { commitNativeDrop } from "../src/features/editor/bridge/native-drop-client";

const HERE = dirname(fileURLToPath(import.meta.url));
const CLIENT_SRC = join(
	HERE,
	"../src/features/editor/bridge/native-drop-client.ts",
);
const TIMELINE_SRC = join(
	HERE,
	"../src/features/editor/timeline/timeline.tsx",
);

/** A representative drop, exactly as `timeline.tsx` builds it. */
function intent() {
	return {
		assetId: "asset-1",
		name: "clip.mp4",
		fileType: "video",
		src: "asset://clip.mp4",
		durationMs: 5000,
		width: 1920,
		height: 1080,
		fps: 30,
		dropTimeMs: 1200,
		targetTrackId: "v1",
	};
}

/**
 * Stub `window.__TAURI_INTERNALS__` and restore it afterwards. Node HAS a
 * `globalThis.window`, so the shim would otherwise throw a TypeError instead of
 * reporting "not in the shell" — the same reason
 * `native-preview-contract.test.ts` stubs it too.
 *
 * `getInternals` validates the whole shape before handing it back, so the stub
 * must carry `transformCallback` + `unregisterCallback` as well as `invoke`;
 * a partial stub is correctly rejected and the call stays inert.
 */
function withInternals(
	invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>,
	run: () => void | Promise<void>,
): Promise<void> {
	const g = globalThis as any;
	const previous = g.window;
	g.window = {
		__TAURI_INTERNALS__: {
			invoke,
			transformCallback: (cb: unknown) => cb,
			unregisterCallback: () => {},
		},
	};
	const restore = () => {
		if (previous === undefined) delete g.window;
		else g.window = previous;
	};
	return Promise.resolve(run()).finally(restore);
}

test("the intent reaches the wire under the camelCase `intent` argument", async () => {
	const calls: { command: string; args: Record<string, unknown> }[] = [];
	await withInternals(
		(command, args) => {
			calls.push({ command, args: args ?? {} });
			return Promise.resolve({
				success: true,
				error: null,
				clip_id: "clip-1",
				track_id: "v1",
				created_track: false,
				project: { id: "p" },
			});
		},
		async () => {
			const result = await commitNativeDrop(intent());
			assert.equal(result.applied, true);
			assert.equal(result.success, true);
		},
	);

	assert.equal(calls.length, 1, "exactly one IPC call");
	assert.equal(calls[0].command, "octavius_drop_media");
	assert.deepEqual(Object.keys(calls[0].args), ["intent"], "exactly one argument");
	assert.deepEqual(calls[0].args.intent, intent(), "the intent passes through verbatim");
});

test("the intent KEYS are the camelCase names the Rust DropIntent expects", async () => {
	// The Rust struct is `#[serde(rename_all = "camelCase")]`, so `fileType`
	// deserializes into `file_type`. A snake_case key here would fail with
	// "missing field `fileType`" and the drop would never land — the same class
	// of silent failure the transition wire contract guards against.
	const calls: { args: Record<string, unknown> }[] = [];
	await withInternals(
		(_command, args) => {
			calls.push({ args: args ?? {} });
			return Promise.resolve({ success: true, error: null });
		},
		async () => {
			await commitNativeDrop(intent());
		},
	);

	const sent = calls[0].args.intent as Record<string, unknown>;
	for (const camel of [
		"assetId",
		"fileType",
		"durationMs",
		"dropTimeMs",
		"targetTrackId",
	]) {
		assert.ok(
			Object.prototype.hasOwnProperty.call(sent, camel),
			`the intent must carry \`${camel}\``,
		);
	}
	for (const snake of ["asset_id", "file_type", "duration_ms", "drop_time_ms"]) {
		assert.ok(
			!Object.prototype.hasOwnProperty.call(sent, snake),
			`the intent must not carry \`${snake}\``,
		);
	}
});

test("off-shell the drop is inert and reports applied: false", async () => {
	// No `__TAURI_INTERNALS__` anywhere in this process.
	const g = globalThis as any;
	const hadWindow = Object.prototype.hasOwnProperty.call(g, "window");
	const previous = hadWindow ? g.window : undefined;
	delete g.window;
	try {
		const result = await commitNativeDrop(intent());
		assert.deepEqual(result, {
			applied: false,
			success: false,
			error: null,
			clipId: null,
			trackId: null,
			createdTrack: false,
			project: null,
		});
	} finally {
		if (hadWindow) g.window = previous;
	}
});

test("a refused drop is a successful call with the product error", async () => {
	// The native side answers a rejected drop with `success: false` and the TS
	// message — that is a VALIDATION outcome, not an IPC fault, so `applied`
	// must stay true and the message must survive.
	await withInternals(
		() =>
			Promise.resolve({
				success: false,
				error: "Audio clips cannot be moved to Video tracks",
				clip_id: null,
				track_id: null,
				created_track: false,
				project: { id: "p" },
			}),
		async () => {
			const result = await commitNativeDrop({ ...intent(), fileType: "audio" });
			assert.equal(result.applied, true, "the call did reach the shell");
			assert.equal(result.success, false, "but the reducer refused it");
			assert.equal(
				result.error,
				"Audio clips cannot be moved to Video tracks",
				"the product message survives the wire",
			);
		},
	);
});

test("a thrown IPC failure resolves with the message instead of rejecting", async () => {
	// The caller is a pointer-event handler: an unhandled rejection here would
	// surface as a console error at best and a broken drag at worst, so the
	// client must convert a transport fault into a reported result.
	await withInternals(
		() => Promise.reject(new Error("ipc write failed")),
		async () => {
			const result = await commitNativeDrop(intent());
			assert.equal(result.applied, true);
			assert.equal(result.success, false);
			assert.equal(result.error, "ipc write failed");
		},
	);
});

test("the wire result is mapped from the Rust snake_case fields", async () => {
	await withInternals(
		() =>
			Promise.resolve({
				success: true,
				error: null,
				clip_id: "clip-9",
				track_id: "v7",
				created_track: true,
				project: { id: "p", rootSequenceId: "seq-1" },
			}),
		async () => {
			const result = await commitNativeDrop(intent());
			assert.equal(result.clipId, "clip-9");
			assert.equal(result.trackId, "v7");
			assert.equal(result.createdTrack, true);
			assert.deepEqual(result.project, { id: "p", rootSequenceId: "seq-1" });
		},
	);
});

test("a malformed wire result degrades to an unsuccessful drop", async () => {
	// Defensive: the shell is ours, but a partial payload must not throw.
	await withInternals(
		() => Promise.resolve(null as unknown),
		async () => {
			const result = await commitNativeDrop(intent());
			assert.equal(result.applied, true);
			assert.equal(result.success, false);
			assert.equal(result.clipId, null);
			assert.equal(result.createdTrack, false);
		},
	);
});

test("the command string stays a source-visible literal", () => {
	// The bridge-wiring gate scans SOURCE TEXT for `invoke("<cmd>")`. Routing
	// the name through a table would blind the tripwire, so it must stay inline.
	const src = readFileSync(CLIENT_SRC, "utf8");
	assert.ok(
		/"octavius_drop_media"/.test(src),
		"the command name must appear as a quoted literal",
	);
	assert.ok(
		/invokeNative<[^>]*>\(\s*"octavius_drop_media"/.test(src),
		"and it must be the argument of invokeNative",
	);
});

test("timeline.tsx mirrors its media drop through this client", () => {
	const src = readFileSync(TIMELINE_SRC, "utf8");
	assert.ok(
		/import\s*\{[^}]*commitNativeDrop[^}]*\}\s*from\s*"\.\.\/bridge\/native-drop-client"/.test(
			src,
		),
		"timeline.tsx must import the drop client",
	);
	assert.ok(
		/commitNativeDrop\s*\(/.test(src),
		"and must call it on the media-drop path",
	);
	// Both placement branches must sit AFTER the mirror is issued, so a single
	// intent feeds both reducers regardless of which branch runs.
	const mirrorAt = src.indexOf("const nativeDrop = commitNativeDrop(");
	const videoAt = src.indexOf("addVideoWithAudioExtraction(mockUpload");
	const fileAt = src.indexOf("addFileToTimeline(mockUpload");
	assert.ok(mirrorAt > 0, "the mirror call must be present");
	assert.ok(videoAt > mirrorAt, "the video branch must follow the mirror");
	assert.ok(fileAt > mirrorAt, "the generic branch must follow the mirror");
});
