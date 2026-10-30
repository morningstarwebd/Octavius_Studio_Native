import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import {
	type GatewayAgentProbeReport,
	type GatewayStatus,
	type GatewayTransport,
	gatewayActivateProvider,
	gatewayAgentProbe,
} from "../src/features/editor/ai/gateway/gateway-client";
import { probeAgentPath } from "../src/features/editor/ai/provider-registry";
import { useAIStore } from "../src/features/editor/ai/store/ai-store";
import type { AIConnectionConfig } from "../src/features/editor/ai/types";

const NATIVE = "../desktop/src-tauri/src";

/** Module roots are thin; the bodies live in per-concern submodules. */
const readTree = (dir: string): string =>
	readdirSync(dir, { withFileTypes: true })
		.sort((a, b) => (a.name < b.name ? -1 : 1))
		.map((entry) => {
			const full = join(dir, entry.name);
			if (entry.isDirectory()) return readTree(full);
			return entry.name.endsWith(".rs") ? readFileSync(full, "utf8") : "";
		})
		.join("\n");

// Phase 1 (AI Gateway foundation) invariants. Agent X traffic still uses the
// old path at this stage — these tests lock the native boundary so the
// transport swap (Phase 2) cannot silently widen secret access.
// The shell corpus spans lib.rs + app.rs (handler list) + commands (wrappers).
const shell = [
	readFileSync(`${NATIVE}/lib.rs`, "utf8"),
	readFileSync(`${NATIVE}/app.rs`, "utf8"),
	readTree(`${NATIVE}/commands`),
].join("\n");
const gateway = readTree(`${NATIVE}/ai/gateway`);
const credentials = readFileSync(`${NATIVE}/ai/credentials.rs`, "utf8");
const providers = readFileSync(`${NATIVE}/ai/providers.rs`, "utf8");
const workerSpawn = [
	readFileSync(`${NATIVE}/browser/runtime.rs`, "utf8"),
	readTree(`${NATIVE}/browser/runtime`),
].join("\n");
const agentChat = readFileSync(
	"./src/features/editor/ai/hooks/use-agent-chat.ts",
	"utf8",
);

test("AI gateway commands are registered and retrieval is impossible", () => {
	for (const command of [
		"octavius_ai_status",
		"octavius_ai_configure",
		"octavius_ai_clear",
		"octavius_ai_generate",
		"octavius_ai_stream",
		"octavius_ai_cancel",
		"octavius_ai_discover",
		"octavius_ai_test",
		"octavius_ai_stream_probe",
	])
		assert.match(shell, new RegExp(command));
	assert.doesNotMatch(shell, /octavius_ai_get_key/);
	assert.doesNotMatch(gateway, /get_password/);
});

test("gateway attaches secrets only at the transport boundary", () => {
	assert.match(gateway, /bearer_auth/);
	assert.match(gateway, /redact_secrets/);
	assert.match(credentials, /Zeroizing/);
	assert.match(credentials, /keyring::Entry/);
	assert.doesNotMatch(credentials, /apiKey/);
});

test("the browser layer cannot reach the AI credentials", () => {
	// This used to assert that the Node worker was spawned with `env_clear()`, so
	// a child browser process could not inherit `API_KEY`. There is no child
	// process any more, which makes that assertion vacuously true — and a
	// vacuously-true security assertion is worse than none, because it looks like
	// coverage.
	//
	// The property that survives is stronger and does not depend on a spawn: the
	// browser module must not reference the credential store or any provider key
	// at all. The browser browses; it does not authenticate to the model.
	const browserFiles = [
		workerSpawn,
		readFileSync(`${NATIVE}/browser/host.rs`, "utf8"),
		readTree(`${NATIVE}/browser/host`),
		readFileSync(`${NATIVE}/browser/embedded.rs`, "utf8"),
	];
	for (const body of browserFiles) {
		for (const forbidden of [
			/credentials::/,
			/CredentialStore/,
			/get_password/,
			/API_KEY/,
			/Authorization:/,
		]) {
			assert.doesNotMatch(
				body,
				forbidden,
				`the browser layer must not touch the model credentials: ${forbidden}`,
			);
		}
	}
});

test("P0-B: two-turn agent probe command is registered with no secret path", () => {
	assert.match(shell, /octavius_ai_stream_probe/);
	assert.match(gateway, /octavius_ai_stream_probe/);
	// The probe executes a side-effect-free ping locally; it must not reach
	// editor stores, media importers, or the browser runtime.
	assert.doesNotMatch(
		gateway,
		/octavius_ai_stream_probe[\s\S]{0,4000}?import_media/,
	);
});

test("P0-B: gatewayAgentProbe invokes the probe with the vault-owned shape", async () => {
	const calls: Array<{ command: string; args?: Record<string, unknown> }> = [];
	const fullReport: GatewayAgentProbeReport = {
		ok: true,
		steps: {
			stream: true,
			tool_call: true,
			tool_exec: true,
			round_trip: true,
			final_text: true,
		},
		latency_ms: 1234,
		error_code: null,
		error_step: null,
	};
	const transport: GatewayTransport = {
		invoke: (command, args) => {
			calls.push({ command, args });
			return Promise.resolve(fullReport as never);
		},
		registerChannel: () => null,
	};
	const report = await gatewayAgentProbe(
		"opencode",
		"big-pickle",
		"https://opencode.ai/zen/v1",
		transport,
	);
	assert.equal(calls.length, 1);
	assert.equal(calls[0]?.command, "octavius_ai_stream_probe");
	assert.deepEqual(calls[0]?.args, {
		providerId: "opencode",
		baseUrl: "https://opencode.ai/zen/v1",
		model: "big-pickle",
	});
	assert.deepEqual(report, fullReport);
});

test("P0-B: probeAgentPath maps a full pass, a step failure, and no gateway", async () => {
	const cfg: AIConnectionConfig = {
		id: "opencode",
		label: "OpenCode",
		baseUrl: "https://opencode.ai/zen/v1",
		model: "big-pickle",
	};
	const passReport: GatewayAgentProbeReport = {
		ok: true,
		steps: {
			stream: true,
			tool_call: true,
			tool_exec: true,
			round_trip: true,
			final_text: true,
		},
		latency_ms: 1500,
		error_code: null,
		error_step: null,
	};
	const passTransport: GatewayTransport = {
		invoke: () => Promise.resolve(passReport as never),
		registerChannel: () => null,
	};
	const pass = await probeAgentPath(cfg, undefined, passTransport);
	assert.equal(pass.ok, true);
	assert.equal(pass.steps?.final_text, true);
	assert.equal(pass.latencyMs, 1500);

	const failReport: GatewayAgentProbeReport = {
		ok: false,
		steps: {
			stream: true,
			tool_call: false,
			tool_exec: false,
			round_trip: false,
			final_text: false,
		},
		latency_ms: 900,
		error_code: "AI_EMPTY_RESPONSE",
		error_step: "tool_call",
	};
	const failTransport: GatewayTransport = {
		invoke: () => Promise.resolve(failReport as never),
		registerChannel: () => null,
	};
	const failed = await probeAgentPath(cfg, undefined, failTransport);
	assert.equal(failed.ok, false);
	assert.match(failed.error ?? "", /tool_call/);

	const noGateway: GatewayTransport = {
		invoke: () => null,
		registerChannel: () => null,
	};
	const missing = await probeAgentPath(cfg, undefined, noGateway);
	assert.equal(missing.ok, false);
	assert.match(missing.error ?? "", /unavailable/);
});

test("P0-B: gatewayAgentProbe surfaces a failed step without throwing", async () => {
	const failed: GatewayAgentProbeReport = {
		ok: false,
		steps: {
			stream: true,
			tool_call: false,
			tool_exec: false,
			round_trip: false,
			final_text: false,
		},
		latency_ms: 900,
		error_code: "AI_EMPTY_RESPONSE",
		error_step: "tool_call",
	};
	const transport: GatewayTransport = {
		invoke: () => Promise.resolve(failed as never),
		registerChannel: () => null,
	};
	const report = await gatewayAgentProbe(
		"opencode",
		"big-pickle",
		"https://opencode.ai/zen/v1",
		transport,
	);
	assert.equal(report?.ok, false);
	assert.equal(report?.error_step, "tool_call");
});

test("P0-D: Agent X performs no blind SDK retries (gateway owns retry policy)", () => {
	assert.match(agentChat, /maxRetries:\s*0/);
	assert.doesNotMatch(agentChat, /maxRetries:\s*[1-9]/);
});

test("P0-D: gateway retry policy is status-aware and stream-safe", () => {
	assert.match(gateway, /fn retry_decision/);
	assert.match(gateway, /fn parse_retry_after_secs/);
	assert.match(gateway, /semantic_started/);
	assert.match(gateway, /Retry-After|retry-after|retry_after/);
});

test("GATE7: provider caps gate stream_options; sizes cover tools; plan telemetry recorded", () => {
	assert.match(providers, /capabilities_for/);
	assert.match(providers, /stream_usage/);
	assert.match(gateway, /tools_bytes=/);
	assert.match(gateway, /messages_bytes=/);
	assert.match(agentChat, /recordAgentPlan/);
});

test("P0-C: activate command is registered and vault-authoritative", () => {
	assert.match(shell, /octavius_ai_activate_provider/);
	assert.match(gateway, /octavius_ai_activate_provider/);
	assert.match(credentials, /activate_provider/);
	assert.match(credentials, /AI_PROVIDER_CREDENTIAL_REQUIRED/);
});

test("P0-C: gatewayActivateProvider invokes activation with id + model", async () => {
	const calls: Array<{ command: string; args?: Record<string, unknown> }> = [];
	const status: GatewayStatus = {
		connected: true,
		provider: "openrouter",
		model: "model-x",
		persisted: true,
	};
	const transport: GatewayTransport = {
		invoke: (command, args) => {
			calls.push({ command, args });
			return Promise.resolve(status as never);
		},
		registerChannel: () => null,
	};
	const res = await gatewayActivateProvider("openrouter", "model-x", transport);
	assert.equal(calls.length, 1);
	assert.equal(calls[0]?.command, "octavius_ai_activate_provider");
	assert.deepEqual(calls[0]?.args, {
		providerId: "openrouter",
		model: "model-x",
	});
	assert.deepEqual(res, status);
});

test("P0-C: activateProvider updates UI state only when the vault activates", async () => {
	const store = useAIStore.getState();
	store.setConnection(null);
	const status: GatewayStatus = {
		connected: true,
		provider: "openrouter",
		model: "model-x",
		persisted: true,
	};
	// Missing credential: vault rejects, UI state must NOT change.
	const missingTransport: GatewayTransport = {
		invoke: () => Promise.reject(new Error("AI_PROVIDER_CREDENTIAL_REQUIRED")),
		registerChannel: () => null,
	};
	const missing = await useAIStore.getState().activateProvider(
		{
			id: "openrouter",
			label: "OpenRouter",
			baseUrl: "https://openrouter.ai/api/v1",
			model: "model-x",
		},
		missingTransport,
	);
	assert.equal(missing.ok, false);
	assert.match(missing.error ?? "", /AI_PROVIDER_CREDENTIAL_REQUIRED/);
	assert.equal(useAIStore.getState().connection, null);
	// Stored credential: vault activates, UI state follows the vault status.
	const okTransport: GatewayTransport = {
		invoke: () => Promise.resolve(status as never),
		registerChannel: () => null,
	};
	const ok = await useAIStore.getState().activateProvider(
		{
			id: "openrouter",
			label: "OpenRouter",
			baseUrl: "https://openrouter.ai/api/v1",
			model: "model-x",
		},
		okTransport,
	);
	assert.equal(ok.ok, true);
	assert.equal(useAIStore.getState().connection?.id, "openrouter");
	assert.equal(useAIStore.getState().connection?.model, "model-x");
	assert.equal(useAIStore.getState().gateway?.provider, "openrouter");
	store.setConnection(null);
});
