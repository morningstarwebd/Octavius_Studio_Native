/**
 * tests/native-export-save-contract.test.ts
 *
 * Wiring contract for `octavius_export_save` — the Download button's native
 * save dialog (download-progress-modal.tsx).
 *
 * The modal is a React component with store hooks and no injected IPC client;
 * rendering it under node:test would need a DOM + React test stack the repo
 * deliberately does not carry. So this is a SOURCE-LEVEL wiring contract, the
 * same pattern as `native-command-scope-contract.test.ts`: it reads the real
 * component code, strips comments (prose is not wiring), and asserts the exact
 * quoted command literal, the camelCase argument object and the unbounded
 * invoke option that lets the user take as long as they need in the dialog.
 *
 * These checks are falsifiable: renaming the command, renaming an argument,
 * sending the asset URL instead of the native path, or reinstating the default
 * timeout each fails a test.
 *
 * RUN: node --import tsx --test tests/native-export-save-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const MODAL_SRC = join(HERE, "../src/features/editor/download-progress-modal.tsx");

/** Strip comments so a documented command name is never mistaken for a call. */
function stripComments(text: string): string {
	return text
		.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " "))
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

function modalCode(): string {
	return stripComments(readFileSync(MODAL_SRC, "utf8"));
}

/** The full `invokeNative<…>("octavius_export_save", …)` call in CODE. */
function saveCall(): string {
	const code = modalCode();
	const start = /invokeNative\s*<[^>]*>\s*\(\s*["'`]octavius_export_save["'`]/.exec(code);
	assert.ok(
		start,
		"download-progress-modal.tsx must call invokeNative(\"octavius_export_save\") in code",
	);
	const end = code.indexOf(");", start.index + start[0].length);
	assert.ok(end > start.index, "the save invoke must be terminated");
	return code.slice(start.index, end + 2);
}

/** First balanced `{…}` in the call — the args object, not the options object. */
function firstObjectLiteral(text: string): string {
	const open = text.indexOf("{");
	assert.ok(open >= 0, "the save invoke must carry an args object");
	let depth = 0;
	for (let i = open; i < text.length; i += 1) {
		if (text[i] === "{") depth += 1;
		else if (text[i] === "}") {
			depth -= 1;
			if (depth === 0) return text.slice(open, i + 1);
		}
	}
	assert.fail("unterminated args object in the save invoke");
}

function objectKeys(objectLiteral: string): string[] {
	const keys: string[] = [];
	for (const m of objectLiteral.matchAll(/([A-Za-z_$][\w$]*)\s*:/g)) keys.push(m[1]);
	return keys;
}

test("the save command is a quoted literal inside an invokeNative call", () => {
	const call = saveCall();
	const command = /["'`](octavius_[A-Za-z0-9_]+)["'`]/.exec(call);
	assert.ok(command, "the invoke must carry a quoted command literal");
	assert.equal(command[1], "octavius_export_save");
	assert.match(
		call,
		/^invokeNative\s*<[^>]*>\s*\(\s*["'`]/,
		"the literal must be the command argument of a real invoke, not a mention",
	);
});

test("the save args are camelCase jobId/suggestedName for the native artifact", () => {
	const args = firstObjectLiteral(saveCall());
	assert.deepEqual(
		objectKeys(args),
		["jobId", "suggestedName"],
		"Tauri binds camelCase keys; snake_case would be silently dropped",
	);
	assert.match(args, /jobId:\s*output\.jobId\b/, "Rust resolves the artifact from the job id");
	assert.match(
		args,
		/suggestedName:\s*["'`][^"'`]+["'`]/,
		"suggestedName must be a concrete filename literal",
	);
	assert.doesNotMatch(args, /output_path|suggested_name/, "no snake_case argument keys");
	assert.doesNotMatch(
		args,
		/output\.url/,
		"the asset URL is outside the webview asset scope and must not be a save fallback",
	);
});

test("the user-driven save dialog disables the invoke timeout", () => {
	const call = saveCall();
	assert.match(
		call,
		/timeoutMs:\s*0\b/,
		"the default 60s bound would reject while the user is still choosing a path",
	);
});
