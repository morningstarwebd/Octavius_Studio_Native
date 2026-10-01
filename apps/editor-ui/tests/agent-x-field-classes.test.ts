import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-field-classes.test.ts — locked plan 05.1 (Phase 7).
 *
 * Every agent tool input is classified once, and the class decides what a
 * missing value means:
 *
 *   required        → missing = ask (NEEDS_INPUT), never default
 *   optional        → missing = a valid, complete call
 *   auto-derivable  → missing resolves ONLY when exactly one safe derivation
 *                     exists, otherwise ask
 *   user-choice     → missing = ask; the agent must never invent it
 *
 * INVARIANT E: no mutation before clarification. A tool that returns
 * NEEDS_INPUT must not have opened an engine batch or dispatched anything.
 */
import {
	type FieldClass,
	needsInput,
	needsInputResult,
} from "../src/features/editor/ai/tools/preconditions";

test("required: missing asks, present proceeds", () => {
	assert.equal(needsInput(undefined, "required", false), true);
	assert.equal(needsInput(null, "required", false), true);
	assert.equal(needsInput("", "required", false), true, "empty string is missing");
	assert.equal(needsInput("aggressive", "required", false), false);
});

test("optional: missing is always valid", () => {
	assert.equal(needsInput(undefined, "optional", false), false);
	assert.equal(needsInput(null, "optional", false), false);
});

test("auto-derivable: resolves only with exactly one safe derivation", () => {
	// e.g. exactly one clip is selected → derivable
	assert.equal(needsInput(undefined, "auto-derivable", true), false);
	// nothing selected, or several candidates → must ask
	assert.equal(needsInput(undefined, "auto-derivable", false), true);
});

test("user-choice: never defaults, even when derivable-looking", () => {
	assert.equal(needsInput(undefined, "user-choice", false), true);
	assert.equal(needsInput(undefined, "user-choice", true), true);
	assert.equal(needsInput("balanced", "user-choice", false), false);
});

test("needsInputResult is a non-mutating, machine-readable ask", () => {
	const res = needsInputResult({
		tool: "remove_silence",
		kind: "clarification",
		resolved: { clipId: "c1" },
		missing: ["mode"],
		question: "How aggressively should I remove silence?",
		choices: ["conservative", "balanced", "aggressive"],
	});
	assert.equal(res.ok, false);
	assert.equal(res.needsInput, true);
	assert.deepEqual(res.missing, ["mode"]);
	assert.equal(res.kind, "clarification");
	// It must not masquerade as a completed mutation.
	assert.equal((res as { verified?: boolean }).verified, undefined);
	assert.equal((res as { changed?: boolean }).changed, undefined);
});

test("a selection ask carries candidates, a parameter ask does not", () => {
	const sel = needsInputResult({
		tool: "import_media",
		kind: "selection",
		resolved: {},
		missing: ["assetId"],
		question: "I found three video files. Which one should I use?",
		candidates: [{ id: "a", name: "a.mp4" }],
	});
	assert.equal(sel.kind, "selection");
	assert.equal(sel.candidates?.length, 1);
	assert.equal(sel.choices, undefined);

	const par = needsInputResult({
		tool: "remove_silence",
		kind: "clarification",
		resolved: {},
		missing: ["mode"],
		question: "How aggressively?",
		choices: ["conservative"],
	});
	assert.equal(par.candidates, undefined);
});

test("every declared field class is one of the four", () => {
	const all: FieldClass[] = [
		"required",
		"optional",
		"auto-derivable",
		"user-choice",
	];
	for (const c of all) assert.equal(typeof c, "string");
	assert.equal(all.length, 4);
});
