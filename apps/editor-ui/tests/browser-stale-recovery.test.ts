// C33 - stale recovery.
//
// `maxRetriesPerAction: 1` is not a tuning knob, and this file is why.
//
// A React re-render usually settles on the second look, so ONE retry recovers the
// common case. A page that does not settle would loop forever, and a loop is
// strictly worse than an error: the user watches a cursor move and nothing
// happens, and the model burns its whole turn budget discovering that.
//
// The distinction this file really exists to pin is between the two stale codes:
//
//   STALE_ELEMENT / TAB_MISMATCH -> the ELEMENT moved. The adapter re-acquires by
//       fingerprint, so the same ref is worth one more try.
//
//   STALE_PAGE -> the whole DOCUMENT is new. Every ref is dead. Retrying the same
//       ref is *guaranteed* to fail again, so this must return a directive
//       instead. Treating the two the same is precisely how a recovery becomes a
//       loop.

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { isStaleRefusal } from "../src/features/browser-agent/types";

const source = readFileSync(
	new URL("../src/features/editor/ai/tools/browser-tools.ts", import.meta.url),
	"utf8",
);

test("STALE_PAGE and STALE_ELEMENT are both recognised as stale", () => {
	assert.equal(isStaleRefusal("STALE_PAGE"), true);
	assert.equal(isStaleRefusal("STALE_ELEMENT"), true);
	assert.equal(isStaleRefusal("TAB_MISMATCH"), true);
});

test("refusals that retrying cannot fix are NOT stale", () => {
	// Each of these fails identically after any number of perceives, so treating
	// one as stale is the start of a loop rather than a recovery.
	for (const code of [
		"VERIFY_FAILED",
		"CREDENTIAL_FIELD_BLOCKED",
		"OWNED_BY_USER",
		"ELEMENT_NOT_FOUND",
		"DRAG_TARGET_LOST",
		"OPTION_NOT_FOUND",
		"ELEMENT_DISABLED",
		"CHORD_DENIED_BROWSER_CHROME",
		"KEY_NOT_ALLOWLISTED",
	]) {
		assert.equal(isStaleRefusal(code), false, `${code} must not be retried`);
	}
});

test("withStaleRecovery retries at most once", () => {
	// The loop is `run(); catch { retry() }` - one `retry()` call site, no loop.
	// Asserted structurally because a behavioural test would need a real browser
	// to be meaningful, and this is the property that matters.
	const helper = /async function withStaleRecovery[\s\S]*?\n}\n/.exec(source);
	assert.ok(helper, "withStaleRecovery was not found");
	assert.ok(
		!/\bwhile\s*\(/.test(helper[0]),
		"withStaleRecovery contains a loop, so a persistent failure never terminates",
	);
	assert.ok(!/\bfor\s*\(/.test(helper[0]), "withStaleRecovery contains a for loop");
	// Exactly one retry call.
	assert.equal(
		(helper[0].match(/options\.retry\(\)/g) ?? []).length,
		1,
		"withStaleRecovery calls retry more than once",
	);
});

test("STALE_PAGE returns a perceive directive instead of retrying", () => {
	// The whole reason the two codes are handled differently.
	const helper = /async function withStaleRecovery[\s\S]*?\n}\n/.exec(source)?.[0] ?? "";
	assert.match(
		helper,
		/code === "STALE_PAGE"/,
		"STALE_PAGE is not distinguished from a stale element",
	);
	// The directive has to be actionable, and it has to be the FIRST thing the
	// model reads - not buried after a retry that will not help.
	assert.match(helper, /Perceive again|browser_perceive/);
	assert.match(
		helper,
		/code === "STALE_PAGE"[\s\S]{0,320}?throw new Error/,
		"STALE_PAGE does not short-circuit to a directive",
	);
});

test("a stale element DOES retry", () => {
	const helper = /async function withStaleRecovery[\s\S]*?\n}\n/.exec(source)?.[0] ?? "";
	assert.match(helper, /return await options\.retry\(\)/);
	// And the retry is the last statement, so a second failure propagates rather
	// than being caught and retried again.
	assert.match(helper, /return await options\.retry\(\);\s*\n\s*}/);
});

test("a non-stale error propagates untouched", () => {
	// Wrapping a `VERIFY_FAILED` in a recovery would hide the evidence that the
	// click hit the backdrop - which is the most useful thing in the response.
	const helper = /async function withStaleRecovery[\s\S]*?\n}\n/.exec(source)?.[0] ?? "";
	assert.match(helper, /if \(!isStaleRefusal\(code\)\) throw error;/);
});

test("a refusal with no retry configured becomes a directive, not a silent success", () => {
	// `browser_hover` and friends are configured with a retry; anything called
	// without one must still fail loudly rather than returning undefined.
	const helper = /async function withStaleRecovery[\s\S]*?\n}\n/.exec(source)?.[0] ?? "";
	assert.match(
		helper,
		/if \(code === "STALE_PAGE" \|\| !options\.retry\)/,
		"a stale refusal with no retry configured does not produce an error",
	);
});

test("every ref-taking tool is wrapped in withStaleRecovery", () => {
	// A tool that forgets the wrapper still works; it just does not recover. The
	// count is what makes a forgotten wrapper visible.
	const wrappers = (source.match(/withStaleRecovery\(/g) ?? []).length;
	// 11 ref-taking tools, minus the two that are wrappers themselves
	// (`browser_keyboard` takes no ref, and the helper is declared once).
	assert.ok(
		wrappers >= 11,
		`only ${wrappers} tools use withStaleRecovery; at least 11 should`,
	);
});

test("the retry count is 1, not configurable", () => {
	// Typed as the literal `1` in `BrowserTaskBudget`, and asserted here so a
	// widening to `number` would need this test deleted deliberately.
	const types = (() => {
		const typesUrl = new URL(
			"../src/features/browser-agent/types.ts",
			import.meta.url,
		);
		try {
			return readFileSync(typesUrl, "utf8");
		} catch {
			const dir = new URL(
				"../src/features/browser-agent/types",
				import.meta.url,
			);
			return readdirSync(dir)
				.filter((f) => /\.(ts|tsx)$/.test(f))
				.sort()
				.map((f) =>
					readFileSync(new URL(`${dir}/${f}`), "utf8"),
				)
				.join("\n");
		}
	})();
	assert.match(types, /maxRetriesPerAction:\s*1;/);
	assert.equal(source.includes("maxRetriesPerAction: 5"), false);
});
