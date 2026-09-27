/**
 * message-mapper.test.ts — the reasoning-rendering regression.
 *
 * A reasoning-first model (nvidia/nemotron-…-reasoning:free) answered "hi"
 * and the gateway delivered 51 events in 2.8s, yet the user saw NOTHING.
 * Cause: AI SDK v7 `ReasoningUIPart` carries its text in `text`, while the
 * mapper read `p.reasoning` (the v5 field), so every reasoning part mapped to
 * an empty string and rendered as an empty collapsed block.
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import { toLegacyMessages } from "../src/features/editor/ai/ui/message-mapper";

test("v7 reasoning parts (text field) are mapped, not dropped", () => {
	const out = toLegacyMessages([
		{
			id: "m1",
			role: "assistant",
			parts: [
				{ type: "reasoning", id: "r0", text: "The user said hi. I should greet them." },
			],
		} as never,
	]);
	const reasoning = out[0]?.parts?.find((p) => p.type === "reasoning");
	assert.ok(reasoning, "expected a reasoning part");
	assert.equal(
		(reasoning as { reasoning: string }).reasoning,
		"The user said hi. I should greet them.",
	);
});

test("a reasoning-only answer is still visible as message content", () => {
	const out = toLegacyMessages([
		{
			id: "m1",
			role: "assistant",
			parts: [{ type: "reasoning", id: "r0", text: "Hello! How can I help?" }],
		} as never,
	]);
	// Otherwise the bubble renders empty and the turn looks like a no-op.
	assert.equal(out[0].content, "Hello! How can I help?");
});

test("real text still wins over reasoning for the bubble content", () => {
	const out = toLegacyMessages([
		{
			id: "m1",
			role: "assistant",
			parts: [
				{ type: "reasoning", id: "r0", text: "internal thoughts" },
				{ type: "text", text: "The actual answer." },
			],
		} as never,
	]);
	assert.equal(out[0].content, "The actual answer.");
});

test("the legacy v5 reasoning field is still accepted", () => {
	const out = toLegacyMessages([
		{
			id: "m1",
			role: "assistant",
			parts: [{ type: "reasoning", reasoning: "old shape" }],
		} as never,
	]);
	assert.equal(
		(out[0]?.parts?.find((p) => p.type === "reasoning") as { reasoning: string }).reasoning,
		"old shape",
	);
});
