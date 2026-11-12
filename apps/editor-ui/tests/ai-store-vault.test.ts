import assert from "node:assert/strict";
/**
 * ai-store-vault.test.ts — Phase 4 key-hygiene invariants (no live key,
 * no Tauri shell; runs in plain node with a stub transport).
 *
 * The store must NEVER retain credential material: keys are transient
 * `submitKey` arguments on their one-way trip to the vault, and no state
 * snapshot may contain them afterwards.
 */
import { test } from "node:test";
import type { GatewayTransport } from "../src/features/editor/ai/gateway/gateway-client";
import { useAIStore } from "../src/features/editor/ai/store/ai-store";

const SECRET = "sk-test-vault-secret-xyz-123";

function resetStore() {
	useAIStore.setState({
		connection: null,
		gateway: null,
		vaultBusy: false,
		lastError: null,
	});
}

function stubTransport(onInvoke?: (command: string) => void): GatewayTransport {
	return {
		invoke<T>(command: string): Promise<T> | null {
			onInvoke?.(command);
			if (command === "octavius_ai_configure") {
				return Promise.resolve({
					connected: true,
					provider: "openai",
					model: "gpt-x",
					persisted: false,
				} as T);
			}
			if (command === "octavius_ai_clear") {
				return Promise.resolve(true as T);
			}
			if (command === "octavius_ai_status") {
				return Promise.resolve({
					connected: false,
					provider: null,
					model: null,
					persisted: false,
				} as T);
			}
			return Promise.resolve(undefined as T);
		},
		registerChannel: () => null,
	};
}

test("submitKey stores a keyless connection and never retains the secret", async () => {
	resetStore();
	let vaultSawSecret = false;
	const transport: GatewayTransport = {
		invoke<T>(
			command: string,
			args?: Record<string, unknown>,
		): Promise<T> | null {
			if (command === "octavius_ai_configure") {
				vaultSawSecret = (args as { apiKey?: string })?.apiKey === SECRET;
				return Promise.resolve({
					connected: true,
					provider: "openai",
					model: "gpt-x",
					persisted: false,
				} as T);
			}
			return stubTransport().invoke(command, args);
		},
		registerChannel: () => null,
	};
	const res = await useAIStore.getState().submitKey({
		id: "openai",
		label: "OpenAI",
		baseUrl: "https://api.openai.com/v1",
		model: "gpt-x",
		apiKey: SECRET,
		persist: false,
		transport,
	});
	assert.equal(res.ok, true);
	assert.equal(vaultSawSecret, true);
	const state = useAIStore.getState();
	assert.equal(state.connection?.model, "gpt-x");
	assert.ok(!("apiKey" in (state.connection ?? {})));
	assert.equal(state.gateway?.connected, true);
	assert.ok(
		!JSON.stringify(state).includes(SECRET),
		"store snapshot must not contain the credential",
	);
});

test("failed submit leaves no connection and no secret behind", async () => {
	resetStore();
	const offShell = await useAIStore.getState().submitKey({
		id: "openai",
		label: "OpenAI",
		baseUrl: "https://api.openai.com/v1",
		model: "gpt-x",
		apiKey: SECRET,
		persist: false,
		transport: { invoke: () => null, registerChannel: () => null },
	});
	assert.equal(offShell.ok, false);
	const state = useAIStore.getState();
	assert.equal(state.connection, null);
	assert.ok(!JSON.stringify(state).includes(SECRET));
});

test("connection carries no credential field at all", () => {
	resetStore();
	useAIStore.getState().setConnection({
		id: "openai",
		label: "OpenAI",
		baseUrl: "https://api.openai.com/v1",
		model: "gpt-x",
	});
	const state = useAIStore.getState();
	assert.ok(!("apiKey" in (state.connection ?? {})));
	assert.ok(!JSON.stringify(state).includes(SECRET));
});

test("forgetKey wipes the vault entry and reports disconnected", async () => {
	resetStore();
	const seen: string[] = [];
	await useAIStore.getState().forgetKey(
		true,
		stubTransport((c) => void seen.push(c)),
	);
	assert.ok(seen.includes("octavius_ai_clear"));
	const state = useAIStore.getState();
	assert.equal(state.gateway?.connected, false);
	assert.ok(!JSON.stringify(state).includes(SECRET));
});

test("restorePersisted rebuilds a keyless connection from a persisted vault", async () => {
	resetStore();
	const transport: GatewayTransport = {
		invoke<T>(command: string): Promise<T> | null {
			if (command === "octavius_ai_status") {
				return Promise.resolve({
					connected: true,
					provider: "openrouter",
					model: "mimo-v2.5-free",
					persisted: true,
				} as T);
			}
			return Promise.resolve(undefined as T);
		},
		registerChannel: () => null,
	};
	const restored = await useAIStore.getState().restorePersisted(transport);
	assert.equal(restored, true);
	const state = useAIStore.getState();
	assert.equal(state.connection?.id, "openrouter");
	assert.equal(state.connection?.model, "mimo-v2.5-free");
	assert.ok(!("apiKey" in (state.connection ?? {})));
	assert.ok(!JSON.stringify(state).includes(SECRET));
});

test("restorePersisted stays disconnected when the vault is empty", async () => {
	resetStore();
	const restored = await useAIStore
		.getState()
		.restorePersisted(stubTransport());
	assert.equal(restored, false);
	assert.equal(useAIStore.getState().connection, null);
});
