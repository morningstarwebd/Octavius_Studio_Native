import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-verification.test.ts — INVARIANT I (locked plan 07.3, Phase 17).
 *
 * `verified` is not a declaration. It means a postcondition was RE-READ from
 * real state after the mutation. A tool that returns `verified: true` without
 * evidence is lying to the agent, and the agent then reports work that never
 * happened.
 */
import {
	type VerifyResult,
	verifyPostcondition,
} from "../src/features/editor/ai/tools/verification";

test("a satisfied postcondition verifies", () => {
	const r = verifyPostcondition(2, (actual) => actual === 2);
	assert.equal(r.verified, true);
	assert.equal(r.actual, 2);
});

test("an unsatisfied postcondition does NOT verify", () => {
	const r = verifyPostcondition(1, (actual) => actual === 2);
	assert.equal(r.verified, false, "must not claim success on a mismatch");
	assert.equal(r.actual, 1);
});

test("a missing value never verifies", () => {
	const r = verifyPostcondition(undefined, () => true);
	assert.equal(r.verified, false);
});

test("timeline placement verifies track AND position", () => {
	const r = verifyPostcondition(
		{ trackId: "V2", from: 10000 },
		(a) => a.trackId === "V2" && Math.abs(a.from - 10000) <= 1,
	);
	assert.equal(r.verified, true);

	const wrongTrack = verifyPostcondition(
		{ trackId: "V1", from: 10000 },
		(a) => a.trackId === "V2",
	);
	assert.equal(wrongTrack.verified, false, "right time, wrong track is a failure");
});

test("an exception in the predicate is a failure, not a crash", () => {
	const r: VerifyResult = verifyPostcondition(5, () => {
		throw new Error("state shape changed");
	});
	assert.equal(r.verified, false);
	assert.match(String(r.reason), /state shape changed/);
});

test("mutating tool results in the registry carry the verification triple", async () => {
	// Source-level gate: the contract is `{ok, verified, changed}` for mutating
	// tools. `remove_silence` previously returned no `verified` at all, which is
	// how a silent default slipped through as a success.
	const fs = await import("node:fs");
	const aiTools = fs.readFileSync(
		`${process.cwd()}/src/features/editor/ai/tools/ai-tools.ts`,
		"utf8",
	);
	assert.match(aiTools, /verified:[\s\S]{0,80}changed:/, "remove_silence must return both");
});
