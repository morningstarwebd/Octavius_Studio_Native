/**
 * tests/shortcut-disabled-deps.test.ts
 *
 * D30: `useShortcut` gates registration on `options.disabled` inside its
 * effect, but `disabled` was not a dependency - a shortcut mounted disabled
 * never registered when it became enabled, and one enabled at mount kept
 * firing after it was disabled.
 *
 * There is no React renderer in this repo, so the invariant is pinned at the
 * source level.
 *
 * RUN: node --import tsx --test tests/shortcut-disabled-deps.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const code = readFileSync(
	join(HERE, "../src/features/editor/hooks/use-shortcuts.ts"),
	"utf8",
);

test("D30: the shortcut effect depends on options.disabled", () => {
	const start = code.indexOf("export function useShortcut(");
	assert.ok(start >= 0);
	const hook = code.slice(start);
	const deps = hook.match(/\}, \[([^\]]*)\]\);/);
	assert.ok(deps, "the effect has a dependency array");
	assert.match(deps[1], /options\.disabled/, "disabled re-runs registration");
});

test("D30: registration is still gated by the disabled flag", () => {
	const start = code.indexOf("export function useShortcut(");
	const hook = code.slice(start);
	assert.match(hook, /if \(disabledRef\.current\) return;/);
});
