import assert from "node:assert/strict";
/**
 * ai-provider-snapshot.test.ts — provider-snapshot contract (Layers 1–3).
 *
 * A (providerId, baseUrl) tuple for a preset provider is immutable: only the
 * preset's canonical endpoint is valid. The store must refuse poisoned pairs,
 * the model factory must loudly reject them (AI_CONFIGURATION_ERROR, never a
 * silent repair), and unknown IPC payloads must normalize to explicit
 * `unknown` diagnostics (never `undefined=N`).
 */
import { test } from "node:test";
import {
	type GatewayTransport,
	normalizeGatewayEvent,
} from "../src/features/editor/ai/gateway/gateway-client";
import { createAgentModel } from "../src/features/editor/ai/model-client";
import { useAIStore } from "../src/features/editor/ai/store/ai-store";
import {
	coerceConnectionToPreset,
	normalizeBaseUrl,
	validateProviderSnapshot,
} from "../src/features/editor/ai/types";

const OPENROUTER_URL = "https://openrouter.ai/api/v1";
const OPENCODE_URL = "https://opencode.ai/zen/v1";

function resetStore() {
	useAIStore.setState({
		connection: null,
		gateway: null,
		vaultBusy: false,
		lastError: null,
	});
}

test("matching preset pairs validate (cosmetic differences tolerated)", () => {
	assert.equal(validateProviderSnapshot("openrouter", OPENROUTER_URL), null);
	assert.equal(
		validateProviderSnapshot("openrouter", `${OPENROUTER_URL}/`),
		null,
	);
	assert.equal(
		validateProviderSnapshot("openrouter", "  https://OPENROUTER.ai/api/v1  "),
		null,
	);
	assert.equal(validateProviderSnapshot("opencode", OPENCODE_URL), null);
});

test("the reported poisoned pair is rejected as AI_BASE_URL_MISMATCH", () => {
	const err = validateProviderSnapshot("opencode", OPENROUTER_URL);
	assert.ok(err);
	assert.equal(err.code, "AI_BASE_URL_MISMATCH");
	assert.match(err.message, /opencode expects/);
	assert.match(err.message, /openrouter\.ai/);
});

test("custom endpoints stay free-form but require a URL", () => {
	assert.equal(validateProviderSnapshot("custom", "https://my.proxy/v1"), null);
	assert.equal(
		validateProviderSnapshot("custom", "  ")?.code,
		"AI_BASE_URL_REQUIRED",
	);
	assert.equal(
		validateProviderSnapshot("nope" as never, OPENROUTER_URL)?.code,
		"AI_PROVIDER_UNKNOWN",
	);
});

test("normalizeBaseUrl lowercases scheme+host only", () => {
	assert.equal(
		normalizeBaseUrl("https://API.OpenAI.com/v1/"),
		"https://api.openai.com/v1",
	);
	assert.equal(
		normalizeBaseUrl("https://example.com/SomePath/"),
		"https://example.com/SomePath",
	);
});

test("coerceConnectionToPreset repairs stale pairs and passes valid ones", () => {
	const repaired = coerceConnectionToPreset({
		id: "opencode",
		label: "OpenCode",
		baseUrl: OPENROUTER_URL,
		model: "big-pickle",
	});
	assert.ok(repaired);
	assert.equal(repaired.repaired, true);
	assert.equal(repaired.connection.baseUrl, OPENCODE_URL);

	const valid = coerceConnectionToPreset({
		id: "openrouter",
		label: "OpenRouter",
		baseUrl: OPENROUTER_URL,
		model: "x/y",
	});
	assert.ok(valid);
	assert.equal(valid.repaired, false);

	assert.equal(
		coerceConnectionToPreset({
			id: "nope" as never,
			label: "Nope",
			baseUrl: OPENROUTER_URL,
			model: "m",
		}),
		null,
	);
});

test("createAgentModel loudly rejects a poisoned pair (no silent repair)", () => {
	assert.throws(
		() =>
			createAgentModel({
				id: "opencode",
				label: "OpenCode",
				baseUrl: OPENROUTER_URL,
				model: "x/y",
			}),
		/AI_CONFIGURATION_ERROR.*AI_BASE_URL_MISMATCH/,
	);
	const model = createAgentModel({
		id: "openrouter",
		label: "OpenRouter",
		baseUrl: OPENROUTER_URL,
		model: "x/y",
	});
	assert.ok(model, "valid snapshot builds a model without throwing");
});

test("normalizeGatewayEvent passes known types through untouched", () => {
	const text = { type: "text_delta", delta: "hi" } as const;
	assert.equal(normalizeGatewayEvent(text), text);
	const done = { type: "done", finish_reason: "stop" } as const;
	assert.equal(normalizeGatewayEvent(done), done);
});

test("normalizeGatewayEvent captures unknown shapes as metadata only", () => {
	const weird = normalizeGatewayEvent({
		type: "weird_chunk",
		payload: "SECRET-VALUE",
		n: 1,
	});
	assert.equal(weird.type, "unknown");
	if (weird.type === "unknown") {
		assert.equal(weird.rawType, "weird_chunk");
		assert.deepEqual(weird.keys, ["type", "payload", "n"]);
		assert.ok(!JSON.stringify(weird).includes("SECRET-VALUE"));
	}
	const missing = normalizeGatewayEvent({ foo: 1 });
	assert.equal(missing.type, "unknown");
	if (missing.type === "unknown") {
		assert.equal(missing.rawType, "missing");
		assert.deepEqual(missing.keys, ["foo"]);
	}
	assert.equal(normalizeGatewayEvent(null).type, "unknown");
});

test("submitKey refuses a poisoned pair without touching the vault", async () => {
	resetStore();
	let invoked = false;
	const transport: GatewayTransport = {
		invoke: () => {
			invoked = true;
			return Promise.resolve({}) as never;
		},
		registerChannel: () => null,
	};
	const res = await useAIStore.getState().submitKey({
		id: "opencode",
		label: "OpenCode",
		baseUrl: OPENROUTER_URL,
		model: "x/y",
		apiKey: "sk-test",
		persist: false,
		transport,
	});
	assert.equal(res.ok, false);
	assert.match(res.error ?? "", /AI_BASE_URL_MISMATCH/);
	assert.equal(invoked, false);
	assert.equal(useAIStore.getState().connection, null);
});

test("activateProvider refuses a poisoned pair without touching the vault", async () => {
	resetStore();
	let invoked = false;
	const transport: GatewayTransport = {
		invoke: () => {
			invoked = true;
			return Promise.resolve({}) as never;
		},
		registerChannel: () => null,
	};
	const res = await useAIStore.getState().activateProvider(
		{
			id: "opencode",
			label: "OpenCode",
			baseUrl: OPENROUTER_URL,
			model: "x/y",
		},
		transport,
	);
	assert.equal(res.ok, false);
	assert.equal(invoked, false);
	assert.equal(useAIStore.getState().connection, null);
});

test("setConnection self-heals a stale pair instead of persisting it", () => {
	resetStore();
	useAIStore.getState().setConnection({
		id: "opencode",
		label: "OpenCode",
		baseUrl: OPENROUTER_URL,
		model: "big-pickle",
	});
	const state = useAIStore.getState();
	assert.equal(state.connection?.id, "opencode");
	assert.equal(state.connection?.baseUrl, OPENCODE_URL);
	assert.match(state.lastError ?? "", /Stale endpoint reset/);
});
