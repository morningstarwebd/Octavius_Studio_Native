import assert from "node:assert/strict";
/**
 * ai-tool-capability.test.ts — P1 tool-capability contract.
 *
 * The planner must know (via the session tool-support cache) that a model
 * cannot call functions BEFORE attaching tools. Actionable asks on a
 * tool-less model get the cannot-execute notice path, never fake success.
 */
import { test } from "node:test";
import {
	clearToolSupportCache,
	getToolSupport,
	setToolSupport,
} from "../src/features/editor/ai/runtime/model-capabilities";
import { planCapabilities } from "../src/features/editor/ai/tools/capability-planner";
import {
	isActionableRequest,
	isTrivialIntent,
	noToolsNotice,
	planRequest,
} from "../src/features/editor/ai/tools/capability-planner";

function actionable(text: string): boolean {
	const plan = planCapabilities(text, null);
	return isActionableRequest(text, plan.profiles);
}

test("tool-support cache round-trips per provider+model", () => {
	clearToolSupportCache();
	assert.equal(getToolSupport("openrouter", "x/y"), null);
	setToolSupport("openrouter", "x/y", false);
	assert.equal(getToolSupport("openrouter", "x/y"), false);
	assert.equal(getToolSupport("openrouter", "x/z"), null);
	assert.equal(getToolSupport("openai", "x/y"), null);
	setToolSupport("OpenRouter", "X/Y", true);
	assert.equal(getToolSupport("openrouter", "x/y"), true);
});

test("tool-support cache ignores empty identities", () => {
	clearToolSupportCache();
	setToolSupport("", "x/y", false);
	setToolSupport("openrouter", "", false);
	setToolSupport("openrouter", "  ", false);
	assert.equal(getToolSupport("", "x/y"), null);
	assert.equal(getToolSupport("openrouter", ""), null);
	clearToolSupportCache();
	assert.equal(getToolSupport("openrouter", "x/y"), null);
});

test("plain timeline edits are actionable", () => {
	assert.equal(actionable("Trim the first 5 seconds"), true);
	assert.equal(actionable("Delete this clip"), true);
	assert.equal(actionable("move clip A after clip B"), true);
});

test("web/media/extract intents are actionable", () => {
	assert.equal(actionable("Find me a cinematic drone shot"), true);
	assert.equal(actionable("Open this URL and extract the pricing"), true);
});

test("chatter is not actionable", () => {
	assert.equal(actionable("hi"), false);
	assert.equal(actionable("thanks!"), false);
	assert.equal(actionable("ok"), false);
});

test("trivial intent: pure chatter matches, everything else falls through", () => {
	for (const text of [
		"hi",
		"Hi!",
		"hey",
		"thanks",
		"thank you!",
		"ok",
		"bye",
		"good morning",
		"how are you?",
	]) {
		assert.equal(isTrivialIntent(text), true, text);
	}
	for (const text of [
		"How do I add captions?",
		"Can you make the first clip 5 seconds?",
		"Find me a cinematic drone shot.",
		"Open this URL and extract the pricing.",
		"What is H.264?",
		"hi, trim the first 5 seconds",
		"https://example.com/x",
		"/provider openrouter",
		"Delete this clip",
		"hi\nbye",
		"this message is definitely way too long to be chatter",
	]) {
		assert.equal(isTrivialIntent(text), false, text);
	}
});

test("actionable notice forbids fake completion", () => {
	const notice = noToolsNotice(true, "x/y");
	assert.match(notice, /cannot perform it with the current model/);
	assert.match(notice, /NEVER claim an action was performed/);
	assert.match(notice, /x\/y/);
});

test("informational notice answers directly without tools", () => {
	const notice = noToolsNotice(false, "x/y");
	assert.match(notice, /Answer directly from knowledge/);
	assert.doesNotMatch(notice, /NEVER claim/);
});

test("planRequest with toolCalling=false yields zero tools", () => {
	const tools = { trim_clip: {}, get_project_summary: {} };
	const res = planRequest("Trim the first 5 seconds", null, tools, {
		toolCalling: false,
	});
	assert.deepEqual(res.profiles, []);
	assert.deepEqual(res.activeTools, []);
});

test("planRequest default path still plans editor tools", () => {
	const tools = { trim_clip: {}, get_project_summary: {} };
	const res = planRequest("Trim the first 5 seconds", null, tools);
	assert.ok(res.activeTools.length > 0);
	const hi = planRequest("hi", null, tools);
	assert.ok(hi.profiles.includes("editor_core"));
});
