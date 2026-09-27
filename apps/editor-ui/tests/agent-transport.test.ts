import assert from "node:assert/strict";
/**
 * agent-transport.test.ts — Phase 3 traffic-flip invariants (no live key,
 * no Tauri shell; runs in plain node).
 *
 * 1. Default transport is the Rust gateway (Agent X no longer gets a
 *    key-carrying JS provider client unless a developer explicitly opts in).
 * 2. Legacy is reachable ONLY via the explicit localStorage flag; unknown
 *    values resolve to gateway.
 * 3. No silent fallback: when the native gateway is unreachable the model
 *    surfaces AI_GATEWAY_UNAVAILABLE and never attempts a direct network
 *    request (which is where the key would travel).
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
	apiKey: "SECRET-MUST-NEVER-TRAVEL",
	model: "gpt-x",
	transport: "browser",
};

function setFlag(value: string | undefined) {
	const store = new Map<string, string>();
	if (value !== undefined) store.set("octavius.ai.transport", value);
	(globalThis as Record<string, unknown>).localStorage = {
		getItem: (key: string) => store.get(key) ?? null,
		setItem: (key: string, val: string) => void store.set(key, val),
		removeItem: (key: string) => void store.delete(key),
	};
}

function clearFlag() {
	(globalThis as Record<string, unknown>).localStorage = undefined;
}

/** V3 identity + generate surface (createAgentModel returns the V2 alias). */
interface GatewayProbe {
	provider: string;
	modelId: string;
	doGenerate: (options: {
		prompt: Array<{ role: string; content: unknown[] }>;
	}) => Promise<unknown>;
}

test("default transport is gateway (no flag, no localStorage)", () => {
	clearFlag();
	assert.equal(resolveAgentTransport(), "gateway");
	assert.equal(isLegacyAgentTransport(), false);
	const model = createAgentModel(CFG) as unknown as GatewayProbe;
	assert.equal(model.provider, "octavius-gateway");
	assert.equal(model.modelId, "openai/gpt-x");
});

test("unknown flag values resolve to gateway, never legacy", () => {
	setFlag("auto");
	assert.equal(resolveAgentTransport(), "gateway");
	setFlag("GATEWAY");
	assert.equal(resolveAgentTransport(), "gateway");
	setFlag("");
	assert.equal(resolveAgentTransport(), "gateway");
	clearFlag();
});

test("explicit legacy flag restores the JS provider client (dev opt-in)", () => {
	setFlag("legacy");
	try {
		assert.equal(resolveAgentTransport(), "legacy");
		assert.equal(isLegacyAgentTransport(), true);
		const model = createAgentModel(CFG) as unknown as GatewayProbe;
		assert.equal(model.provider, "openai.chat");
	} finally {
		clearFlag();
	}
});

test("no silent fallback: unreachable gateway surfaces a clear error with zero direct network traffic", async () => {
	clearFlag();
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
