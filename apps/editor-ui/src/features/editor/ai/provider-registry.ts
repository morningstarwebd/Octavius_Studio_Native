import {
	type GatewayAgentProbeReport,
	type GatewayAgentProbeSteps,
	type GatewayConnectionTest,
	type GatewayTransport,
	gatewayAgentProbe,
	gatewayDiscover,
	gatewayTest,
	nativeTransport,
} from "./gateway/gateway-client";
import { redactSecrets } from "./security/credentials";
import type { AIConnectionConfig } from "./types";

export interface ModelDiscoveryResult {
	models: string[];
	/** Human-readable, credential-free failure reason (discovery failed). */
	error?: string;
	/** True when the provider answered with any HTTP status (host reachable). */
	reachable?: boolean;
}

/**
 * Phase 5: model discovery runs through the Rust AI Gateway
 * (`octavius_ai_discover`), which attaches the vault credential server-side.
 * The browser never sees or sends the key. `signal` only honors a
 * pre-aborted signal — gateway IPC itself has no abort channel.
 */
export async function listModels(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<ModelDiscoveryResult> {
	if (!cfg.baseUrl) return { models: [], error: "Base URL is required." };
	if (signal?.aborted) return { models: [], error: "Cancelled." };

	let models: string[] | null;
	try {
		models = await gatewayDiscover(cfg.id, cfg.baseUrl, transport);
	} catch (err) {
		return {
			models: [],
			error: redactSecrets(err instanceof Error ? err.message : String(err)),
		};
	}
	if (!models) {
		return {
			models: [],
			error: "Native AI gateway is unavailable (not running under Tauri).",
		};
	}
	return { models, reachable: true };
}

export interface ConnectionTestResult {
	ok: boolean;
	error?: string;
	warning?: string;
	/** True when a real inference request returned output for the selected model. */
	modelResponding?: boolean;
	/** Provider answered but the selected model is rate-limited (HTTP 429). */
	rateLimited?: boolean;
	/** Coarse category so the UI can distinguish failure modes. */
	category?: "ok" | "auth" | "ratelimit" | "model" | "network" | "provider";
}

/**
 * Phase 5: connectivity + readiness check runs through the Rust AI Gateway
 * (`octavius_ai_test`) — a real minimal inference against the SELECTED model
 * with the vault credential. No key material in JS.
 */
export async function testConnection(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<ConnectionTestResult> {
	if (!cfg.baseUrl) {
		return { ok: false, error: "Base URL is required." };
	}
	if (!cfg.model) {
		return { ok: false, error: "A model name is required to test." };
	}
	if (signal?.aborted) {
		return { ok: false, error: "Cancelled.", category: "network" };
	}

	let probe: GatewayConnectionTest | null;
	try {
		probe = await gatewayTest(cfg.id, cfg.model, cfg.baseUrl, transport);
	} catch (err) {
		return {
			ok: false,
			error: redactSecrets(err instanceof Error ? err.message : String(err)),
			category: "network",
		};
	}
	if (!probe) {
		return {
			ok: false,
			error: "Native AI gateway is unavailable (not running under Tauri).",
			category: "network",
		};
	}
	if (probe.rate_limited) {
		return {
			ok: true,
			rateLimited: true,
			modelResponding: false,
			category: "ratelimit",
			warning:
				probe.message ??
				`Connected to ${cfg.label}, but the selected model is currently rate-limited. Try another model or wait ~30-60s before retrying.`,
		};
	}
	if (!probe.ok) {
		const category =
			probe.category === "auth" ||
			probe.category === "ratelimit" ||
			probe.category === "model" ||
			probe.category === "network" ||
			probe.category === "provider"
				? probe.category
				: ("provider" as const);
		return {
			ok: false,
			error: probe.message ?? "Connection failed.",
			category,
		};
	}
	return { ok: true, modelResponding: true, category: "ok" };
}

/** Exposed for layered error reporting that must never leak secrets. */
export function safeErrorMessage(err: unknown): string {
	const raw = err instanceof Error ? err.message : String(err);
	return redactSecrets(raw);
}

export interface TransportParityResult {
	ok: boolean;
	error?: string;
	/** Coarse category so the UI can distinguish failure modes. */
	category?: ConnectionTestResult["category"];
	/** Provider answered but the selected model is rate-limited (HTTP 429). */
	rateLimited?: boolean;
}

/**
 * Step 1 of the acceptance sequence: MINIMAL transport conformance.
 * Same provider + same model + same vault credential, NO tools, "Say OK".
 * Success proves provider transport works and separates it from the Agent X
 * harness (planner + tools), which is probed separately by `probeAgentPath`.
 * A 401/404/429 here keeps its own classification — it is never converted
 * into AI_EMPTY_RESPONSE.
 */
export async function probeTransportParity(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<TransportParityResult> {
	const res = await testConnection(cfg, signal, transport);
	if (res.ok && !res.rateLimited) return { ok: true, category: "ok" };
	return {
		ok: false,
		error:
			res.error ??
			res.warning ??
			"Transport parity failed: the provider did not answer the no-tools probe.",
		category: res.category,
		rateLimited: res.rateLimited,
	};
}

export interface AgentProbeResult {
	ok: boolean;
	error?: string;
	/** Per-step outcome of the two-turn probe (stream/tool_call/tool_exec/round_trip/final_text). */
	steps?: GatewayAgentProbeSteps;
	latencyMs?: number;
	/** Which probe step failed (`stream` | `tool_call` | `tool_exec` | `round_trip` | `final_text`). */
	errorStep?: GatewayAgentProbeReport["error_step"];
	/** Provider answered but is rate-limited (HTTP 429 surfaced mid-probe). */
	rateLimited?: boolean;
}

/**
 * P0-B: agent-path readiness runs the REAL agent contract server-side
 * (`octavius_ai_stream_probe`): streaming + tool-call emission + local
 * side-effect-free ping execution + tool-result round-trip + final text.
 * A passing result proves Agent X can complete a tool loop, not just that
 * the provider credential works (which is all `testConnection` proves).
 */
export async function probeAgentPath(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<AgentProbeResult> {
	if (!cfg.baseUrl) {
		return { ok: false, error: "Base URL is required." };
	}
	if (!cfg.model) {
		return { ok: false, error: "A model name is required to test." };
	}
	if (signal?.aborted) {
		return { ok: false, error: "Cancelled." };
	}

	let report: GatewayAgentProbeReport | null;
	try {
		report = await gatewayAgentProbe(cfg.id, cfg.model, cfg.baseUrl, transport);
	} catch (err) {
		return { ok: false, error: safeErrorMessage(err) };
	}
	if (!report) {
		return {
			ok: false,
			error: "Native AI gateway is unavailable (not running under Tauri).",
		};
	}
	if (report.ok) {
		return { ok: true, steps: report.steps, latencyMs: report.latency_ms };
	}
	const code = report.error_code ?? "AI_PROVIDER";
	const step = report.error_step ?? undefined;
	if (code === "AI_RATELIMIT" || code === "AI_RATE_LIMIT") {
		return {
			ok: false,
			steps: report.steps,
			latencyMs: report.latency_ms,
			errorStep: step,
			rateLimited: true,
			error: `Agent path rate-limited at step "${step ?? "unknown"}". Wait ~30-60s and retry, or pick another model.`,
		};
	}
	return {
		ok: false,
		steps: report.steps,
		latencyMs: report.latency_ms,
		errorStep: step,
		error: `Agent path failed at step "${step ?? "unknown"}" (${code}).`,
	};
}
