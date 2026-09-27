import {
	type GatewayConnectionTest,
	type GatewayTransport,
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
