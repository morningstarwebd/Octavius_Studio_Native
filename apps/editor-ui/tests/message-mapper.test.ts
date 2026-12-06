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

test("P2-15: a denied approval maps to a cancelled result, not done", () => {
	const out = toLegacyMessages([
		{
			id: "m1",
			role: "assistant",
			parts: [
				{
					type: "tool-remove_silence",
					state: "approval-responded",
					toolCallId: "c1",
					toolName: "remove_silence",
					input: { clipId: "clip-1" },
					approval: { id: "a1", approved: false },
				},
			],
		} as never,
	]);
	const part = out[0]?.parts?.find((p) => p.type === "tool-invocation");
	const invocation = (part as { toolInvocation?: { result?: Record<string, unknown> } }).toolInvocation;
	assert.equal(invocation?.result?.approved, false);
	assert.equal(
		invocation?.result?.__cancelled,
		true,
		"denied approvals must carry __cancelled so ToolActivity renders the red X, not the green check",
	);
});

test("P2-15: an approved approval maps to a plain approved result (no cancelled flag)", () => {
	const out = toLegacyMessages([
		{
			id: "m1",
			role: "assistant",
			parts: [
				{
					type: "tool-remove_silence",
					state: "approval-responded",
					toolCallId: "c1",
					toolName: "remove_silence",
					input: { clipId: "clip-1" },
					approval: { id: "a1", approved: true },
				},
			],
		} as never,
	]);
	const part = out[0]?.parts?.find((p) => p.type === "tool-invocation");
	const invocation = (part as { toolInvocation?: { result?: Record<string, unknown> } }).toolInvocation;
	assert.equal(invocation?.result?.approved, true);
	assert.equal(invocation?.result?.__cancelled, undefined);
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
