/**
 * tests/native-scopes-contract.test.ts
 *
 * Color scopes must come from the Rust engine, not from base64 frame buffers
 * shipped to JavaScript. This test drives the REAL `fetchNativeScopes()` through
 * a stubbed `window.__TAURI_INTERNALS__` and pins its wire contract:
 *
 *   - the exact quoted command literal, with no payload (the shell reads the
 *     active sequence itself);
 *   - the typed-array conversion the canvas scopes consume;
 *   - off-shell / empty / rejected responses are "no data", never a throw;
 *   - the source call carries `timeoutMs: 500`, the hang bound for a heavy
 *     native computation (asserted from code so the number cannot drift).
 *
 * RUN: node --import tsx --test tests/native-scopes-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { fetchNativeScopes } from "../src/features/editor/panels/color-workspace/scopes/native-scopes-client";

const HERE = dirname(fileURLToPath(import.meta.url));
const CLIENT_SRC = join(
	HERE,
	"../src/features/editor/panels/color-workspace/scopes/native-scopes-client.ts",
);

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

type InvokeFn = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

function withInternals(invoke: InvokeFn, run: () => Promise<void>): Promise<void> {
	const holder = globalThis as unknown as { window?: unknown };
	const previous = holder.window;
	holder.window = {
		__TAURI_INTERNALS__: {
			invoke,
			transformCallback: () => 0,
			unregisterCallback: () => undefined,
		},
	};
	const restore = () => {
		if (previous === undefined) delete holder.window;
		else holder.window = previous;
	};
	return Promise.resolve().then(run).finally(restore);
}

function withoutWindow(run: () => Promise<void>): Promise<void> {
	const holder = globalThis as unknown as { window?: unknown };
	const previous = holder.window;
	delete holder.window;
	return Promise.resolve()
		.then(run)
		.finally(() => {
			if (previous !== undefined) holder.window = previous;
		});
}

function wire(waveform: number[] = [1, 2, 3]) {
	return {
		sequence: 7,
		revision: 2,
		waveform,
		rgbParade: [
			[10, 11],
			[20, 21],
			[30, 31],
		],
		histogram: [[1], [2], [3], [4]],
		vectorscopeU: [0.5, -0.5],
		vectorscopeV: [0.25, -0.25],
		vectorscopeLength: 2,
	};
}

test("native shell fetches scopes with a payload-free call and typed arrays", async () => {
	const calls: Call[] = [];
	await withInternals(
		(command, args) => {
			calls.push({ command, args });
			return Promise.resolve(wire());
		},
		async () => {
			const result = await fetchNativeScopes();
			assert.equal(result.sequence, 7);
			const data = result.data;
			assert.ok(data, "a non-empty wire response becomes ScopeData");
			assert.ok(data.waveform instanceof Uint16Array);
			assert.deepEqual([...data.waveform], [1, 2, 3]);
			assert.equal(data.rgbParade.length, 3);
			assert.ok(data.rgbParade.every((channel) => channel instanceof Uint16Array));
			assert.equal(data.histogram.length, 4);
			assert.ok(data.histogram.every((channel) => channel instanceof Uint32Array));
			assert.ok(data.vectorscopeU instanceof Float32Array);
			assert.ok(data.vectorscopeV instanceof Float32Array);
			assert.equal(data.vectorscopeLength, 2);
		},
	);

	assert.deepEqual(calls, [{ command: "octavius_compute_scopes", args: undefined }]);
});

test("off-shell returns no data without issuing IPC", async () => {
	await withoutWindow(async () => {
		assert.deepEqual(await fetchNativeScopes(), { data: null, sequence: null });
	});
});

test("an empty waveform is no data, not an error", async () => {
	await withInternals(
		() => Promise.resolve(wire([])),
		async () => {
			assert.deepEqual(await fetchNativeScopes(), { data: null, sequence: null });
		},
	);
});

test("a rejected native call resolves to no data instead of throwing", async () => {
	await withInternals(
		() => Promise.reject(new Error("scope computation failed")),
		async () => {
			assert.deepEqual(await fetchNativeScopes(), { data: null, sequence: null });
		},
	);
});

test("the native call is explicitly bounded by a 500ms timeout", () => {
	const code = readFileSync(CLIENT_SRC, "utf8")
		.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " "))
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
	const start = /invokeNative\s*<[^>]*>\s*\(\s*["'`]octavius_compute_scopes["'`]/.exec(code);
	assert.ok(start, "the scopes client must call invokeNative with the literal");
	const end = code.indexOf(");", start.index + start[0].length);
	assert.ok(end > start.index);
	const call = code.slice(start.index, end + 2);
	assert.match(call, /timeoutMs:\s*500\b/, "scopes must never hang the UI past 500ms");
	assert.match(
		call,
		/octavius_compute_scopes\s*["'`]\s*,\s*undefined\b/,
		"the shell reads the active sequence; no payload should be marshalled",
	);
});
