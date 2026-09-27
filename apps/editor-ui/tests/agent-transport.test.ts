import assert from "node:assert/strict";
/**
 * agent-transport.test.ts — Phase 5 transport locks (no live key, no Tauri
 * shell; runs in plain node).
 *
 * There is exactly one transport: the Rust gateway. These tests lock that:
 * 1. Agent X always gets the gateway model (`octavius-gateway`).
 * 2. A stale `octavius.ai.transport=legacy` flag (Phase 3 remnant) is
 *    IGNORED — the key-in-WebView path must not come back, even by hand.
 * 3. No silent fallback: an unreachable gateway surfaces
 *    AI_GATEWAY_UNAVAILABLE with zero direct network traffic.
 */
import { test } from "node:test";
import { createAgentModel } from "../src/features/editor/ai/model-client";
import {
	isLegacyAgentTransport,
	resolveAgentTransport,
} from "../src/features/editor/ai/transport";
import type { AIConnectionConfig } from "../src/features/editor/ai/types";

const CFG: AIConnectionConfig = {
	id: "openai",
	label: "OpenAI",
	baseUrl: "https://api.openai.com/v1",
	model: "gpt-x",
	transport: "browser",
};

/** V3 identity + generate surface (createAgentModel returns the V2 alias). */
interface GatewayProbe {
	provider: string;
	modelId: string;
	doGenerate: (options: {
		prompt: Array<{ role: string; content: unknown[] }>;
	}) => Promise<unknown>;
}

test("agent transport is always the gateway", () => {
	assert.equal(resolveAgentTransport(), "gateway");
	assert.equal(isLegacyAgentTransport(), false);
	const model = createAgentModel(CFG) as unknown as GatewayProbe;
	assert.equal(model.provider, "octavius-gateway");
	assert.equal(model.modelId, "openai/gpt-x");
});

test("a stale legacy flag is ignored (fallback cannot be re-enabled)", () => {
	(globalThis as Record<string, unknown>).localStorage = {
		getItem: () => "legacy",
		setItem: () => undefined,
		removeItem: () => undefined,
	};
	try {
		assert.equal(resolveAgentTransport(), "gateway");
		assert.equal(isLegacyAgentTransport(), false);
		const model = createAgentModel(CFG) as unknown as GatewayProbe;
		assert.equal(model.provider, "octavius-gateway");
	} finally {
		(globalThis as Record<string, unknown>).localStorage = undefined;
	}
});

test("no silent fallback: unreachable gateway surfaces a clear error with zero direct network traffic", async () => {
	const model = createAgentModel(CFG) as unknown as GatewayProbe;
	assert.equal(model.provider, "octavius-gateway");

	const calls: string[] = [];
	const realFetch = globalThis.fetch;
	(globalThis as Record<string, unknown>).fetch = async (input: unknown) => {
		calls.push(String(input));
		throw new Error("must not be called");
	};
	try {
		await assert.rejects(
			() =>
				model.doGenerate({
					prompt: [{ role: "user", content: [{ type: "text", text: "hi" }] }],
				}),
			/AI_GATEWAY_UNAVAILABLE/,
		);
	} finally {
		globalThis.fetch = realFetch;
	}
	assert.deepEqual(calls, []);
});
