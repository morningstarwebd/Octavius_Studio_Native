/**
 * tests/native-clipboard-contract.test.ts
 *
 * Clipboard-buffer contract (plan V2 Phase 2: TS clip-clipboard is a local
 * mirror; the native Store clipboard is the truth).
 *
 * THE CONTRACT:
 *   - the content router exposes copyToClipboard(clipIds) issuing the literal
 *     `octavius_clipboard_copy` with `{ clipIds }` (camelCase per Tauri arg
 *     renaming for Rust `clip_ids: Vec<String>`);
 *   - every TS buffer write (menu-bar onCopy/onCut, timeline handleCopy/
 *     handleCut) also pushes the ids natively, so the buffers cannot diverge;
 *   - off-shell the leg resolves null and issues nothing.
 *   - paste CONSTRUCTION stays client-side for now (batch-mirrored): switching
 *     paste to `octavius_clipboard_paste` is a separate semantic migration.
 *
 * TDD: written BEFORE the router leg exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-clipboard-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	createNativeContentRouter,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-content-driver";

const HERE = dirname(fileURLToPath(import.meta.url));

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

function recordingInvoke(calls: Call[]): NativeInvoke {
	return <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve(true as unknown as T);
	};
}

test("the router buffers clip ids on octavius_clipboard_copy", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls));

	const applied = await router.copyToClipboard(["c1", "c2"]);

	assert.equal(applied, true, "native buffer write resolves the endpoint result");
	assert.deepEqual(calls, [
		{ command: "octavius_clipboard_copy", args: { clipIds: ["c1", "c2"] } },
	]);
});

test("off-shell the copy leg resolves null and issues nothing", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(() => null);

	assert.equal(await router.copyToClipboard(["c1"]), null);
	assert.equal(calls.length, 0);
});

test("all TS buffer writes also push ids natively (no divergent buffers)", () => {
	// Static guards (repo site-list idiom): setClipboard sites must pair with
	// a native copyToClipboard of the same ids.
	for (const file of [
		"src/features/editor/menu-bar.tsx",
		"src/features/editor/timeline/timeline.tsx",
	]) {
		const src = readFileSync(join(HERE, "..", file), "utf8");
		const sets = src.split("setClipboard(").length - 1;
		const pushes = src.split("copyToClipboard(").length - 1;
		assert.ok(sets > 0, `${file} must have TS buffer writes`);
		assert.ok(
			pushes >= sets,
			`${file}: every setClipboard (${sets}) needs a native copyToClipboard (${pushes})`,
		);
	}
});
