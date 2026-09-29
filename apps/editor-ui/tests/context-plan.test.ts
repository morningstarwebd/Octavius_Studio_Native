/**
 * Context-plan contract (Phase 2 of the Agent X control plane).
 *
 * `prepareStep` used to build EVERY context block before it had decided
 * anything about the request:
 *
 *   buildProjectDigest() → composePersonalization() → await buildBrowserContext()
 *   → …then classify → …then plan tools
 *
 * so a "hi" paid for a full editor-state walk plus an async browser status
 * round-trip, and every non-browser request shipped a BROWSER SESSION block
 * the model had no tool to act on.
 *
 * The control plane inverts the order: classify + plan first (pure string
 * work), then decide which context blocks that plan actually needs, then
 * build only those.
 *
 * Run with: node --import tsx --test tests/context-plan.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import { planContext } from "../src/features/editor/ai/runtime/context-plan";

test("CONTEXT-TRIVIAL: greetings build no digest and no browser block", () => {
	const plan = planContext({ mode: "trivial", profiles: ["editor_core"] });
	assert.equal(plan.digest, false, "greeting must not walk editor state");
	assert.equal(
		plan.browser,
		false,
		"greeting must not hit the browser service",
	);
	assert.equal(plan.personalization, true);
	assert.ok(plan.reason.length > 0, "every decision states a reason");
});

test("CONTEXT-CHAT: chat-only models keep the project digest", () => {
	const plan = planContext({ mode: "chat-only", profiles: [] });
	assert.equal(plan.digest, true, "a state question still needs the digest");
	assert.equal(plan.browser, false, "no tools → no live browser state");
});

test("CONTEXT-AGENT: editor work injects the digest", () => {
	for (const profiles of [
		["editor_core"],
		["editor_core", "color"],
		["editor_core", "media"],
		["editor_core", "export"],
	]) {
		const plan = planContext({ mode: "agent", profiles });
		assert.equal(plan.digest, true, `digest for ${profiles.join("+")}`);
		assert.equal(
			plan.browser,
			false,
			`no browser block for ${profiles.join("+")}`,
		);
	}
});

test("CONTEXT-BROWSER: browser plans get the live session block", () => {
	for (const profiles of [
		["editor_core", "web", "deep_browser"],
		["editor_core", "web", "deep_browser", "extract"],
	]) {
		const plan = planContext({ mode: "agent", profiles });
		assert.equal(plan.browser, true, `browser block for ${profiles.join("+")}`);
		assert.equal(plan.digest, true, "digest still present alongside browser");
	}
});

test("CONTEXT-INVARIANT: browser implies digest, trivial implies nothing", () => {
	for (const mode of ["trivial", "chat-only", "agent"] as const) {
		for (const profiles of [
			[],
			["editor_core"],
			["editor_core", "deep_browser"],
			["web", "deep_browser", "extract"],
		]) {
			const plan = planContext({ mode, profiles });
			if (plan.browser) {
				assert.equal(
					plan.digest,
					true,
					"never ship browser state without project state",
				);
			}
			if (mode === "trivial") {
				assert.equal(plan.digest, false);
				assert.equal(plan.browser, false);
			}
		}
	}
});

test("CONTEXT-TELEMETRY: the reason names the deciding rule", () => {
	assert.match(
		planContext({ mode: "trivial", profiles: [] }).reason,
		/chatter|trivial|greeting/i,
	);
	assert.match(
		planContext({ mode: "agent", profiles: ["deep_browser"] }).reason,
		/browser/i,
	);
	assert.match(
		planContext({ mode: "agent", profiles: ["editor_core"] }).reason,
		/digest|editor/i,
	);
});
