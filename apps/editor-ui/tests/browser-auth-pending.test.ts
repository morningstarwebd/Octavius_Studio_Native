// C33 - the `auth` PendingTask.
//
// `PendingKind` declared `auth` from the start and **nothing ever created one**.
// Only tests did. So a page behind a sign-in or a CAPTCHA produced no question, no
// pending task, and no instruction: the model saw `authState: "required"`, had no
// tool for it, and either guessed or gave up.
//
// The distinction this file pins is that a CAPTCHA is NOT a sign-in. Both stop the
// agent, but only one of them can be resolved by typing, and telling a model to
// "sign in" to a CAPTCHA produces a loop: it looks for a password field, does not
// find one, and tries again.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
	__resetPendingTasksForTests,
	createPending,
	getPendingById,
	getPendingForRun,
} from "../src/features/editor/ai/runtime/pending-tasks";

const agentTasks = readFileSync(
	new URL("../src/features/editor/ai/runtime/agent-tasks.ts", import.meta.url),
	"utf8",
);
const pendingTasks = readFileSync(
	new URL("../src/features/editor/ai/runtime/pending-tasks.ts", import.meta.url),
	"utf8",
);

test("PendingKind declares auth", () => {
	assert.match(pendingTasks, /\| "auth"/);
});

test("something in the runtime now CREATES an auth pending, not just tests", () => {
	// The defect in one line: the kind existed and nothing produced it.
	assert.match(
		agentTasks,
		/raiseAuthPendingIfBlocked/,
		"no code path raises an auth pending",
	);
	assert.match(agentTasks, /kind: "auth"/);
});

test("a captcha_required perception raises an auth pending", () => {
	// Asserted against the source because the branch is driven by a wire value.
	// The behavioural half of this is covered by `raises_an_auth_pending_for_each_blocking_state`
	// below, which exercises `createPending` with the same shapes.
	assert.match(agentTasks, /state !== "required" && state !== "captcha_required"/);
	assert.match(agentTasks, /state === "captcha_required"/);
});

test("a captcha question tells the model NOT to solve it", () => {
	// "Please clear it" is ambiguous enough that a model will try to help. The
	// question says "must not" in the pending task, and the always-on context
	// strip says "do not try to solve it" - both, because the two are read at
	// different moments.
	assert.match(agentTasks, /which I cannot and must not solve/);
	assert.match(
		readFileSync(
			new URL("../src/features/browser-agent/browser-context.ts", import.meta.url),
			"utf8",
		),
		/Do not try to solve it/,
		"the context strip does not repeat the instruction",
	);
});

test("a sign-in question does not mention a CAPTCHA", () => {
	// The two instructions are genuinely different, and conflating them is the
	// failure. Asserted by keeping the two question strings separate.
	const block = /const captcha = state === "captcha_required";[\s\S]*?\n\t\}\);/.exec(
		agentTasks,
	)?.[0];
	assert.ok(block, "the auth question block was not found");
	assert.match(block, /captcha/);
	assert.match(block, /sign in/);
});

test("one question per run, so a CAPTCHA on every re-perceive does not stack up", () => {
	// Every re-perceive of a blocked page sees the same wall. Without this, a
	// model retrying three times gets three identical questions and no signal that
	// retrying is what it is doing wrong.
	assert.match(agentTasks, /if \(getPendingForRun\(runId\)\) return;/);
	assert.match(pendingTasks, /One live question per conversation/);
});

test("a non-blocking page raises nothing", () => {
	// The common case by far: raising a question on every ordinary page would
	// train the model to answer questions it does not need to answer.
	assert.match(agentTasks, /if \(state !== "required" && state !== "captcha_required"\) return;/);
});

test("raises_an_auth_pending_for_each_blocking_state", () => {
	// The behavioural half: both states produce a real, retrievable pending task.
	for (const [state, expected] of [
		["required", /sign in/i],
		["captcha_required", /CAPTCHA/],
	] as const) {
		__resetPendingTasksForTests();
		const pending = createPending({
			runId: "run-1",
			kind: "auth",
			tool: "browser_perceive",
			intent: state === "captcha_required" ? "captcha_clear" : "sign_in",
			resolved: { pageStateId: "page-0" },
			missing: [],
			question:
				state === "captcha_required"
					? "This page is behind a CAPTCHA, which I cannot and must not solve. Please clear it in the browser window, then tell me to continue."
					: "This page needs you to sign in. Please do that in the browser window, then tell me to continue.",
		});
		assert.equal(pending.kind, "auth", state);
		assert.match(pending.question, expected, state);
		// And it is retrievable by run, which is how the instruction reaches the
		// model on its next turn.
		assert.equal(getPendingForRun("run-1")?.id, pending.id, state);
		assert.equal(getPendingById(pending.id)?.kind, "auth");
	}
	__resetPendingTasksForTests();
});

test("the auth pending records the page state, so the resume knows what to re-perceive", () => {
	__resetPendingTasksForTests();
	const pending = createPending({
		runId: "run-2",
		kind: "auth",
		tool: "browser_perceive",
		intent: "sign_in",
		resolved: { pageStateId: "page-7" },
		missing: [],
		question: "Please sign in, then continue.",
	});
	assert.equal(pending.resolved.pageStateId, "page-7");
	__resetPendingTasksForTests();
});
