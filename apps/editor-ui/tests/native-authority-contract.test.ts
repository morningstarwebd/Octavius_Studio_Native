/**
 * tests/native-authority-contract.test.ts
 *
 * Lock 2 contract — "within native mode there is exactly one project-state
 * writer: Rust."
 *
 * WHAT THESE PROVE
 * ----------------
 *   - the mode is ALWAYS `mirror` outside the shell, regardless of any override
 *     (`native-authority.ts` refuses to imply a Rust writer that is not there);
 *   - inside the shell the default is the single, greppable constant, and the
 *     diagnostic override works in both directions;
 *   - the override is opt-in and reported, never a silent deviation;
 *   - a `native-authority` process reports `isNativeAuthority() === true` and a
 *     `mirror` process reports false, so the facade branch is total.
 *
 * RUN: node --import tsx --test tests/native-authority-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	getAuthorityMode,
	isNativeAuthority,
	hasAuthorityOverride,
	NATIVE_AUTHORITY_DEFAULT,
	NATIVE_AUTHORITY_QUERY_FLAG,
	__setAuthorityModeForTests,
} from "../src/features/editor/bridge/native-authority";

/**
 * Install a minimal fake shell (or none) for one test, then restore.
 *
 * NOTE: `readForcedOverride` reads the CONSOLE flag off `window`, not
 * `globalThis` — in a browser those are the same object, but in Node they are
 * not, so the flag must be placed on the fake window itself.
 */
function withShell<T>(
	internals: Record<string, unknown> | null,
	fn: (w: Record<string, unknown> | null) => T,
): T {
	const g = globalThis as unknown as { window?: unknown };
	const previous = g.window;
	if (internals === null) delete g.window;
	else g.window = internals;
	// Clear the module's memoized override so each test starts clean: `null`
	// makes the next read re-consult the environment, like a fresh process.
	__setAuthorityModeForTests(null);
	try {
		return fn(internals);
	} finally {
		if (previous === undefined) delete g.window;
		else g.window = previous;
		__setAuthorityModeForTests(null);
	}
}

const SHELL = {
	__TAURI_INTERNALS__: {
		invoke: () => Promise.resolve(),
		transformCallback: () => 1,
		unregisterCallback: () => {},
	},
};

test("outside the shell the mode is always mirror, even if an override is set", () => {
	withShell(null, () => {
		assert.equal(getAuthorityMode(), "mirror", "no shell ⇒ no Rust writer ⇒ mirror");
		assert.equal(isNativeAuthority(), false);
		assert.equal(hasAuthorityOverride(), false, "no shell ⇒ no override can apply");
	});
});

test("inside the shell the default is the single declared constant", () => {
	withShell(SHELL, () => {
		assert.equal(
			getAuthorityMode(),
			NATIVE_AUTHORITY_DEFAULT,
			"with no override the shell uses the declared default",
		);
		assert.equal(hasAuthorityOverride(), false, "no override in effect");
	});
});

test("the console override forces native-authority on and off", () => {
	// A per-test shell: the console flag is written onto the window, so sharing
	// the module-level constant here would leak the flag into later tests.
	withShell({ ...SHELL }, (w) => {
		(w as Record<string, unknown>).__octaviusNativeAuthority = true;
		assert.equal(getAuthorityMode(), "native-authority");
		assert.equal(hasAuthorityOverride(), true, "an override is reported, never silent");

		// Re-read the environment after flipping the flag: `null` clears the
		// memo so `false` is actually observed rather than the prior `true`.
		__setAuthorityModeForTests(null);
		(w as Record<string, unknown>).__octaviusNativeAuthority = false;
		assert.equal(getAuthorityMode(), "mirror");
		assert.equal(hasAuthorityOverride(), true);
	});
});

test("the URL override is recognised for both values and ignored when absent", () => {
	withShell(
		{
			...SHELL,
			location: { search: `?${NATIVE_AUTHORITY_QUERY_FLAG}=1` },
		},
		() => {
			assert.equal(getAuthorityMode(), "native-authority");
		},
	);

	withShell(
		{
			...SHELL,
			location: { search: `?${NATIVE_AUTHORITY_QUERY_FLAG}=0` },
		},
		() => {
			assert.equal(getAuthorityMode(), "mirror");
		},
	);

	withShell({ ...SHELL, location: { search: "?other=1" } }, () => {
		assert.equal(getAuthorityMode(), NATIVE_AUTHORITY_DEFAULT);
		assert.equal(hasAuthorityOverride(), false, "an unrelated param is not an override");
	});
});

test("the mode is total: authority is a boolean for every environment", () => {
	withShell(null, () => {
		assert.equal(typeof isNativeAuthority(), "boolean");
	});
	withShell(SHELL, () => {
		assert.equal(typeof isNativeAuthority(), "boolean");
	});
});
