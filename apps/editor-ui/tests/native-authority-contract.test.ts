/**
 * tests/native-authority-contract.test.ts
 *
 * Contract: there is no selectable authority mode. In the packaged app the
 * Tauri host is present, so Rust is the sole writer. A script injected into
 * the page cannot flip the editor back into a dual-writer mirror through a URL
 * flag or a console global.
 *
 * RUN: node --import tsx --test tests/native-authority-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { isNativeAuthority } from "../src/features/editor/bridge/native-authority";

const SHELL = {
	__TAURI_INTERNALS__: {
		invoke: () => Promise.resolve(),
		transformCallback: () => 1,
		unregisterCallback: () => {},
	},
};

function withWindow<T>(w: Record<string, unknown> | null, fn: () => T): T {
	const g = globalThis as unknown as { window?: unknown };
	const previous = g.window;
	if (w === null) delete g.window;
	else g.window = w;
	try {
		return fn();
	} finally {
		if (previous === undefined) delete g.window;
		else g.window = previous;
	}
}

test("inside the shell Rust is the sole writer", () => {
	withWindow(SHELL, () => {
		assert.equal(isNativeAuthority(), true);
	});
});

test("no page-controlled flag can restore a dual-writer mirror", () => {
	withWindow(
		{
			...SHELL,
			__octaviusNativeAuthority: false,
			location: { search: "?nativeAuthority=0" },
		},
		() => {
			assert.equal(isNativeAuthority(), true);
		},
	);
});

test("with no Tauri host the local store stays a self-contained fallback", () => {
	withWindow(null, () => {
		assert.equal(isNativeAuthority(), false);
	});
});
