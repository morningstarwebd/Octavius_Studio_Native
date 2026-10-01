import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-grant.test.ts — INVARIANT G (locked plan 03.2, Phase 12).
 *
 * The capability grant is MONOTONIC within a task. Re-classifying from the
 * latest user text every step used to shrink it:
 *
 *   "find sunset footage"  → deep_browser granted
 *   "the second one"       → planner sees no browser words → grant collapses
 *
 * That breaks every multi-step workflow. The grant may GROW (escalation); it
 * may never shrink until the run ends.
 */
import {
	__resetRunGrantsForTests,
	escalateGrant,
	getRunGrant,
	initRunGrant,
	releaseRunGrant,
} from "../src/features/editor/ai/runtime/capability-grant";

test("INVARIANT G: the grant never shrinks within a run", () => {
	__resetRunGrantsForTests();
	initRunGrant("run-1", ["editor_core", "deep_browser", "media"]);

	// A follow-up message that plans to fewer profiles must not remove any.
	const after = escalateGrant("run-1", ["editor_core"]);
	assert.ok(after.includes("deep_browser"), "browser capability must survive");
	assert.ok(after.includes("media"), "media capability must survive");
	assert.ok(after.includes("editor_core"));

	// An EMPTY re-plan also must not revoke anything.
	assert.deepEqual(escalateGrant("run-1", []).sort(), [
		"deep_browser",
		"editor_core",
		"media",
	]);
	__resetRunGrantsForTests();
});

test("escalation adds capabilities (media_library joins the run)", () => {
	__resetRunGrantsForTests();
	initRunGrant("run-2", ["editor_core", "deep_browser", "media"]);
	const g = escalateGrant("run-2", ["media_library"]);
	assert.ok(g.includes("media_library"), "new capability is granted");
	assert.ok(g.includes("deep_browser"), "existing capability retained");
	assert.equal(new Set(g).size, g.length, "no duplicates");
	__resetRunGrantsForTests();
});

test("the multi-step media workflow keeps every capability it needs", () => {
	__resetRunGrantsForTests();
	// step 1: "find sunset footage"
	initRunGrant("run-3", ["editor_core", "web", "deep_browser", "media"]);
	// step 2: "the second one"  → planner may see nothing browser-ish
	let g = escalateGrant("run-3", []);
	assert.ok(g.includes("deep_browser"), "T6 click still possible");
	// step 3: "download it"
	g = escalateGrant("run-3", ["deep_browser"]);
	assert.ok(g.includes("deep_browser"));
	// step 4: "import it" → escalate to media_library
	g = escalateGrant("run-3", ["media_library"]);
	assert.ok(g.includes("media_library"));
	// step 5: "put it on V2" → editor_core still present
	g = escalateGrant("run-3", ["editor_core"]);
	assert.ok(g.includes("editor_core"));
	assert.ok(g.includes("deep_browser"));
	assert.ok(g.includes("media_library"));
	__resetRunGrantsForTests();
});

test("grants are per-run and released at the end", () => {
	__resetRunGrantsForTests();
	initRunGrant("run-a", ["editor_core"]);
	initRunGrant("run-b", ["deep_browser"]);
	assert.deepEqual(getRunGrant("run-a"), ["editor_core"]);
	assert.deepEqual(getRunGrant("run-b"), ["deep_browser"]);

	releaseRunGrant("run-a");
	assert.equal(getRunGrant("run-a"), null, "released run has no grant");
	// run-b is unaffected.
	assert.deepEqual(getRunGrant("run-b"), ["deep_browser"]);
	__resetRunGrantsForTests();
});

test("an unknown run has no grant until initialised", () => {
	__resetRunGrantsForTests();
	assert.equal(getRunGrant("never-seen"), null);
	// Escalating an unknown run initialises it rather than crashing.
	assert.deepEqual(escalateGrant("never-seen", ["editor_core"]), ["editor_core"]);
	__resetRunGrantsForTests();
});

test("grant order is stable and deduplicated", () => {
	__resetRunGrantsForTests();
	initRunGrant("run-4", ["editor_core", "web"]);
	const g = escalateGrant("run-4", ["web", "editor_core", "web"]);
	assert.deepEqual(g, ["editor_core", "web"], "stable order, no duplicates");
	__resetRunGrantsForTests();
});
