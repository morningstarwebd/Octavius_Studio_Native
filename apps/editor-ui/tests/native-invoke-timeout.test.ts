/**
 * native-invoke-timeout.test.ts
 *
 * The Tauri shell logs "[TAURI] Couldn't find callback id ..." when the
 * frontend reloads while Rust is running an async operation. In that case the
 * JS callback id is dead and the `invoke()` promise NEVER settles — neither
 * resolves nor rejects. Every `await invokeNative(...)` written as a bare
 * await then hangs forever (busy spinner, no error bar, agent run stalled).
 *
 * `invokeNative` must therefore bound every command with a timeout so a
 * dropped callback surfaces as a rejection the existing catch paths already
 * handle.
 *
 * RUN: node --import tsx --test tests/native-invoke-timeout.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	DEFAULT_INVOKE_TIMEOUT_MS,
	invokeNative,
} from "../src/features/editor/bridge/native-event-bridge";

type InvokeFn = (cmd: string, args?: unknown) => Promise<unknown>;

function installHost(invoke: InvokeFn): () => void {
	const holder = globalThis as unknown as { window?: unknown };
	const prev = holder.window;
	holder.window = {
		__TAURI_INTERNALS__: {
			invoke,
			transformCallback: () => 0,
			unregisterCallback: () => undefined,
		},
	};
	return () => {
		if (prev === undefined) delete holder.window;
		else holder.window = prev;
	};
}

function removeWindow(): () => void {
	const holder = globalThis as unknown as { window?: unknown };
	const prev = holder.window;
	delete holder.window;
	return () => {
		if (prev !== undefined) holder.window = prev;
	};
}

test("a dropped callback (never-settling invoke) rejects instead of hanging", async () => {
	const restore = installHost(() => new Promise(() => {}));
	try {
		const pending = invokeNative("octavius_browser_open", undefined, {
			timeoutMs: 40,
		});
		assert.ok(pending, "in-shell invoke must return a promise");
		await assert.rejects(pending, (error: unknown) => {
			assert.match(String((error as Error)?.message ?? error), /octavius_browser_open/);
			assert.match(String((error as Error)?.message ?? error), /timed out/i);
			return true;
		});
	} finally {
		restore();
	}
});

test("a healthy invoke resolves through untouched", async () => {
	const restore = installHost(async () => ({ running: true }));
	try {
		const result = await invokeNative<{ running: boolean }>(
			"octavius_browser_status",
			undefined,
			{ timeoutMs: 1000 },
		);
		assert.deepEqual(result, { running: true });
	} finally {
		restore();
	}
});

test("a native rejection propagates as-is (not masked by the timeout)", async () => {
	const restore = installHost(async () => {
		throw new Error("shell says no");
	});
	try {
		const pending = invokeNative("octavius_browser_open", undefined, { timeoutMs: 1000 });
		assert.ok(pending, "in-shell invoke must return a promise");
		await assert.rejects(pending, /shell says no/);
	} finally {
		restore();
	}
});

test("off-shell invoke still returns null", async () => {
	const restore = removeWindow();
	try {
		assert.equal(invokeNative("octavius_browser_open"), null);
	} finally {
		restore();
	}
});

test("the default timeout is finite and sane", () => {
	assert.ok(
		Number.isFinite(DEFAULT_INVOKE_TIMEOUT_MS),
		"the default timeout must be a finite number",
	);
	assert.ok(DEFAULT_INVOKE_TIMEOUT_MS > 0, "the default timeout must be positive");
	assert.ok(
		DEFAULT_INVOKE_TIMEOUT_MS <= 120_000,
		`default ${DEFAULT_INVOKE_TIMEOUT_MS}ms is too long to be a hang guard`,
	);
});
