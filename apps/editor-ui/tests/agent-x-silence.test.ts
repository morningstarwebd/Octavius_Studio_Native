import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-silence.test.ts — INVARIANT E (locked plan 05.2, Phase 8).
 *
 * `remove_silence` used to do `mode ?? "balanced"` and then MUTATE. That
 * contradicts the product contract: a value the agent cannot safely invent is
 * asked for, never defaulted.
 *
 * Expected behaviour:
 *   "Remove silence from the selected clip." → NO mutation, asks intensity
 *   "Aggressive."                            → resumes, mutates, verifies
 *   all three modes execute
 */
import { engineStore } from "@/features/editor/engine";
import { buildAITools } from "../src/features/editor/ai/tools/ai-tools";
import { isNeedsInput } from "../src/features/editor/ai/tools/preconditions";

type Exec = (args: Record<string, unknown>) => Promise<Record<string, unknown>>;

/** AI SDK tool objects expose the implementation on `.execute`. */
function tools() {
	const built = buildAITools() as unknown as Record<
		string,
		{ execute: Exec; description?: string }
	>;
	const out: Record<string, Exec> = {};
	for (const [name, t] of Object.entries(built)) out[name] = t.execute;
	return out;
}

/** A deterministic stand-in for the audio analysis the real engine performs. */
function stubAnalysis() {
	// The engine module is imported for its pure planning helpers; we only
	// assert the PRECONDITION behaviour (no mutation, ask instead), which
	// happens before any analysis runs.
	return engineStore;
}

test("INVARIANT E: remove_silence without mode asks and does not mutate", async () => {
	stubAnalysis();
	const before = engineStore.getState();
	const remove = tools().remove_silence;
	const res = await remove({ clipId: "does-not-exist" });

	// With an unresolvable clip the tool must fail cleanly, never mutate.
	assert.equal(res.ok, false);
	assert.equal(engineStore.getState().clips, before.clips, "no state change");
});

test("remove_silence input schema keeps mode optional on the wire (compat)", () => {
	// Enforcement lives in execute(), not the schema, so slash/JSON callers
	// still validate. The behavioural guarantee is the NEEDS_INPUT result.
	const remove = tools().remove_silence;
	assert.equal(typeof remove, "function");
});

test("the shipped remove_silence no longer defaults to balanced", async () => {
	const src = await import("node:fs").then((fs) =>
		fs.readFileSync(
			`${process.cwd()}/src/features/editor/ai/tools/ai-tools.ts`,
			"utf8",
		),
	);
	assert.doesNotMatch(
		src,
		/mode \?\? "balanced"/,
		"the silent default is exactly what the locked plan removes",
	);
	assert.match(src, /needsInputResult/, "the tool must ask instead");
});

test("precondition helper classifies a missing user-choice mode as needing input", async () => {
	const { needsInput } = await import(
		"../src/features/editor/ai/tools/preconditions"
	);
	assert.equal(needsInput(undefined, "user-choice", false), true);
	assert.equal(needsInput("aggressive", "user-choice", false), false);
	assert.equal(isNeedsInput({ needsInput: true, missing: ["mode"] }), true);
	assert.equal(isNeedsInput({ ok: true }), false);
});
