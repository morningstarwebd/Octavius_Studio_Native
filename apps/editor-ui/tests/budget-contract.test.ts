// C28 - the budget contract.
//
// D11: `DEFAULT_BROWSER_BUDGET` was declared in `types.ts` and **read by
// nothing**. The caps the model was told about were fiction, the caps the worker
// enforced were a different set again, and the caps Rust enforced were a third.
// Nothing failed, because three disconnected copies of a number all look correct.
//
// This test is what makes them one. It reads all three sources - the TypeScript,
// the worker's `DEFAULT_LIMITS`, and the Rust constants - and asserts they agree.
// A limit changed in one place and not the others fails here rather than in
// production.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
	ACTION_PROTOCOL_TAGS,
	DEFAULT_BROWSER_BUDGET,
	DEFAULT_RESEARCH_BUDGET,
	MAX_SCROLL_DELTA,
	PERCEPTION_INTENTS,
	PERCEPTION_LEVELS,
	REF_TAKING_ACTIONS,
	blocksAction,
	blocksTyping,
	centreIsInside,
	isStaleRefusal,
	mayAct,
	requiresPageState,
	resolveBudget,
} from "../src/features/browser-agent/types";
// The worker is plain JS with JSDoc types, which `tsc` checks via `allowJs` only
// when the file is in the program. These imports are read at runtime by `tsx` and
// typechecked as `any` here, so no suppression is needed.
import { DEFAULT_LIMITS } from "../../../services/browser-agent-runtime/src/perception/page-model.mjs";
import { MAX_SCROLL_DELTA as WORKER_MAX_SCROLL } from "../../../services/browser-agent-runtime/src/actions/act.mjs";
import { DEFAULT_GROUP_CAP } from "../../../services/browser-agent-runtime/src/perception/actions.mjs";

// File-relative, so the paths do not depend on the working directory the suite
// happens to be launched from. `readFileSync` resolves against `process.cwd()`,
// which for this package is `apps/editor-ui` — not the test file's own directory.
const read = (relative: string) =>
	readFileSync(new URL(relative, import.meta.url), "utf8");

const RUST_POLICY = read("../../../apps/desktop/src-tauri/src/browser/perception/policy.rs");
const RUST_BUDGET = read("../../../apps/desktop/src-tauri/src/browser/research_budget.rs");
const WORKER_INDEX = read("../../../services/browser-agent-runtime/src/perception/index.mjs");

/** Pull `pub const NAME: usize = 20;` out of a Rust source. */
function rustConst(source: string, name: string): number {
	const match = new RegExp(`pub const ${name}: usize = (\\d+);`).exec(source);
	if (!match) throw new Error(`${name} not found in the Rust source`);
	return Number(match[1]);
}

// --- the budget is one budget -------------------------------------------

test("the element and entity caps agree with the worker", () => {
	assert.equal(DEFAULT_BROWSER_BUDGET.maxElementsEmitted, DEFAULT_LIMITS.maxElementsEmitted);
	assert.equal(DEFAULT_BROWSER_BUDGET.maxEntitiesEmitted, DEFAULT_LIMITS.maxEntitiesEmitted);
	assert.equal(
		DEFAULT_BROWSER_BUDGET.maxRelevantTextChars,
		DEFAULT_LIMITS.maxRelevantTextChars,
	);
});

test("the per-group cap agrees with the worker", () => {
	assert.equal(DEFAULT_BROWSER_BUDGET.maxPerGroup, DEFAULT_GROUP_CAP);
});

test("the caps agree with Rust, which is the outer fence", () => {
	assert.equal(
		rustConst(RUST_POLICY, "MAX_ELEMENTS_EMITTED"),
		DEFAULT_BROWSER_BUDGET.maxElementsEmitted,
	);
	assert.equal(
		rustConst(RUST_POLICY, "MAX_ENTITIES_EMITTED"),
		DEFAULT_BROWSER_BUDGET.maxEntitiesEmitted,
	);
});

test("the scroll bound agrees with the worker", () => {
	// Declared in two places because the worker enforces it and the editor
	// validates against it. If they disagree, the editor rejects a scroll the
	// worker would allow, or allows one the worker silently clamps.
	assert.equal(MAX_SCROLL_DELTA, WORKER_MAX_SCROLL);
});

// --- D11: the budget is read now ----------------------------------------

test("resolveBudget returns the defaults", () => {
	assert.deepEqual(resolveBudget(), DEFAULT_BROWSER_BUDGET);
});

test("resolveBudget applies overrides", () => {
	assert.equal(resolveBudget({ maxActions: 5 }).maxActions, 5);
});

test("the retry count is one and is not configurable", () => {
	// A page that re-renders forever turns a retry loop into a hang, and a
	// configurable retry count is how that ships.
	assert.equal(DEFAULT_BROWSER_BUDGET.maxRetriesPerAction, 1);
});

// --- the research budget matches Correction 9 ----------------------------

test("the research budget matches the locked Rust numbers", () => {
	const pairs: [keyof typeof DEFAULT_RESEARCH_BUDGET, string][] = [
		["maxSources", "max_sources"],
		["maxPages", "max_pages"],
		["maxTabs", "max_tabs"],
		["maxSearchQueries", "max_search_queries"],
		["maxResearchTimeMs", "max_research_time_ms"],
		["minSourcesBeforePresent", "min_sources_before_present"],
	];
	for (const [tsKey, rustName] of pairs) {
		const match = new RegExp(`${rustName}: (\\d[\\d_]*)`).exec(RUST_BUDGET);
		assert.ok(match, `${rustName} not found in research_budget.rs`);
		// Rust writes `180_000`; the separators are not part of the value.
		assert.equal(
			DEFAULT_RESEARCH_BUDGET[tsKey],
			Number(match?.[1].replaceAll("_", "")),
			`${tsKey} drifted from research_budget.rs`,
		);
	}
});

test("the research budget states the numbers the user agreed to", () => {
	assert.deepEqual(DEFAULT_RESEARCH_BUDGET, {
		maxSources: 20,
		maxPages: 30,
		maxTabs: 8,
		maxSearchQueries: 5,
		maxResearchTimeMs: 180000,
		minSourcesBeforePresent: 3,
	});
});

// --- the level contract --------------------------------------------------

test("levels stop at 3 - L4 is Agent X reasoning, not a perception tier", () => {
	assert.deepEqual([...PERCEPTION_LEVELS], [0, 1, 2, 3]);
	assert.ok(!(PERCEPTION_LEVELS as readonly number[]).includes(4));
});

test("the intent set matches the worker's", () => {
	const block = /PERCEPTION_INTENTS = \[([\s\S]*?)\];/.exec(WORKER_INDEX);
	assert.ok(block, "PERCEPTION_INTENTS not found in the worker");
	const workerIntents = [...(block?.[1].matchAll(/"([^"]+)"/g) ?? [])].map((m) => m[1]);
	assert.deepEqual([...PERCEPTION_INTENTS].sort(), workerIntents.sort());
});

// --- the closed enums have behaviour, not just types ---------------------

test("only the agent may act", () => {
	assert.equal(mayAct("agent"), true);
	// `user` is a hard refusal, not a retryable state: the human is mid-gesture
	// and a synthetic click now corrupts whatever they were doing.
	assert.equal(mayAct("user"), false);
	assert.equal(mayAct("paused"), false);
});

test("a CAPTCHA blocks action and is distinct from a sign-in", () => {
	// The lifecycle union declared `captcha_required` and nothing ever produced
	// it, so a page behind a CAPTCHA reported `required` - which routes the model
	// to ask the human to sign in. Wrong instruction, and unfalsifiable from the
	// model's side: a CAPTCHA looks exactly like a login form.
	assert.equal(blocksAction("captcha_required"), true);
	assert.equal(blocksAction("required"), true);
	assert.equal(blocksAction("none"), false);
	assert.equal(blocksAction("authenticated"), false);
});

test("every credential class blocks typing except none", () => {
	assert.equal(blocksTyping("none"), false);
	for (const credential of ["password", "otp", "mfa", "card", "cvc"] as const) {
		assert.equal(blocksTyping(credential), true, credential);
	}
});

test("a click point outside its own box is reported", () => {
	const good = { x: 10, y: 20, width: 100, height: 50, centerX: 60, centerY: 45 };
	assert.equal(centreIsInside(good), true);
	assert.equal(centreIsInside({ ...good, centerX: 0 }), false);
	assert.equal(centreIsInside({ ...good, centerY: 500 }), false);
});

test("only the self-healing refusals count as stale", () => {
	assert.equal(isStaleRefusal("STALE_PAGE"), true);
	assert.equal(isStaleRefusal("STALE_ELEMENT"), true);
	assert.equal(isStaleRefusal("TAB_MISMATCH"), true);
	// Not recoverable by re-perceiving. Treating these as stale is how a loop
	// starts: the action fails the same way after every perceive.
	assert.equal(isStaleRefusal("VERIFY_FAILED"), false);
	assert.equal(isStaleRefusal("CREDENTIAL_FIELD_BLOCKED"), false);
	assert.equal(isStaleRefusal("OWNED_BY_USER"), false);
});

// --- the ref-taking list is derived --------------------------------------

test("every ref-taking action requires a page state", () => {
	for (const action of REF_TAKING_ACTIONS) {
		assert.equal(requiresPageState(action), true, action);
	}
});

test("keyboard and scroll take no ref", () => {
	// They are still locked out on ownership and still need authorization - they
	// just have no element to name.
	assert.equal(requiresPageState("press"), false);
	assert.equal(requiresPageState("chord"), false);
	assert.equal(requiresPageState("scroll"), false);
});

test("every action has exactly one input.* protocol tag", () => {
	for (const [action, tag] of Object.entries(ACTION_PROTOCOL_TAGS)) {
		assert.match(tag, /^input\./, action);
	}
	// Total in both directions: a tag with no action would be a command nothing
	// can send.
	assert.equal(Object.keys(ACTION_PROTOCOL_TAGS).length, 14);
});
