import { createOpenAICompatible } from "@ai-sdk/openai-compatible";
import type { LanguageModel } from "ai";
import { createGatewayModel } from "./gateway/gateway-model";
import { redactSecrets } from "./security/credentials";
import { isLegacyAgentTransport } from "./transport";
import { type AIConnectionConfig, PROVIDER_PRESETS } from "./types";

/** Stateless same-origin relay route for probe-confirmed CORS-blocked providers. */
export const AI_PROXY_PATH = "/api/ai-proxy";

/** Resolve the transport mode for a connection (data-driven per provider preset). */
export function transportFor(cfg: AIConnectionConfig): "browser" | "relay" {
	return cfg.transport ?? PROVIDER_PRESETS[cfg.id]?.transport ?? "browser";
}

/**
 * Build a request URL for a provider-relative path (e.g. "models"),
 * honoring the transport mode. Used by model calls (via the fetch wrapper)
 * and by the provider registry (discovery / connection test).
 */
export function providerRequestUrl(
	cfg: AIConnectionConfig,
	path: string,
): string {
	const base = cfg.baseUrl.replace(/\/+$/, "");
	const target = `${base}/${path.replace(/^\/+/, "")}`;
	if (transportFor(cfg) === "relay") {
		return `${AI_PROXY_PATH}?target=${encodeURIComponent(target)}`;
	}
	return target;
}

/**
 * Build an actionable, credential-free description of a network-level fetch
 * failure (CORS vs unreachable vs local-server misconfig).
 */
export function describeNetworkFailure(
	url: string,
	err: unknown,
	relay: boolean,
): string {
	const origin = (() => {
		try {
			return new URL(url).origin;
		} catch {
			return null;
		}
	})();

	const sameOrigin =
		typeof window !== "undefined" &&
		origin != null &&
		origin === window.location.origin;

	let hint: string;
	if (relay) {
		hint = `Relayed request to ${origin ?? url} failed. The ${AI_PROXY_PATH} route could not reach the provider — check the dev server network and the provider status.`;
	} else if (sameOrigin) {
		hint = `Same-origin request to ${origin ?? url} failed. Check the dev server / network connection.`;
	} else if (origin?.includes("localhost") || origin?.includes("127.0.0.1")) {
		hint = `Request to local server ${origin} failed. If this is Ollama, start it with OLLAMA_ORIGINS=http://localhost:3000 so the browser may call it.`;
	} else {
		hint = `Cross-origin request to ${origin ?? url} failed. This is almost always a CORS rejection by the provider (the browser blocks the response) or an unreachable host.`;
	}

	return `${hint} (original: ${(err as Error)?.message ?? String(err)})`;
}

/**
 * Wraps global fetch to:
 * 1. Route traffic for probe-confirmed CORS-blocked providers through the
 *    stateless /api/ai-proxy relay (same-origin), keeping the browser-direct
 *    path for CORS-friendly providers.
 * 2. Turn the browser's opaque `TypeError: Failed to fetch` into an actionable
 *    diagnosis. No credential material is ever included in messages.
 */
function createProviderFetch(cfg: AIConnectionConfig): typeof fetch {
	const base = (globalThis.fetch as typeof fetch).bind(globalThis);
	const relay = transportFor(cfg) === "relay";

	return async (input: RequestInfo | URL, init?: RequestInit) => {
		const url =
			typeof input === "string"
				? input
				: input instanceof URL
					? input.toString()
					: (input as Request).url;

		try {
			if (relay) {
				// Headers (incl. Authorization) and body are forwarded verbatim by the
				// relay; the key is attached per request by the SDK and never stored.
				const rewritten = `${AI_PROXY_PATH}?target=${encodeURIComponent(url)}`;
				return await base(rewritten, init);
			}
			return await base(input, init);
		} catch (err) {
			const message = `[ai] Network request failed -> ${redactSecrets(describeNetworkFailure(url, err, relay))}`;
			throw new Error(message);
		}
	};
}

/**
 * Create a Vercel AI SDK language model bound to the user's provider.
 * The API key is attached HERE and ONLY here — at the network boundary.
 * No other module in the agent layer receives the credential.
 *
 * @deprecated Phase 3 dev-only fallback. Production traffic goes through
 * {@link createAgentModel} (Rust gateway). Do not call this from new code.
 */
export function createLanguageModel(cfg: AIConnectionConfig): LanguageModel {
	const provider = createOpenAICompatible({
		name: cfg.id,
		baseURL: cfg.baseUrl,
		apiKey: cfg.apiKey || "unset",
		headers: cfg.headers,
		fetch: createProviderFetch(cfg),
	});

	return provider(cfg.model);
}

/**
 * Phase 3 traffic flip: build the model Agent X actually runs on.
 *
 * Default is the Rust gateway adapter — `cfg.apiKey` is NOT read on this
 * path (the vault owns the credential). The legacy JS provider client is
 * used only when a developer explicitly opts in (see `transport.ts`), and
 * gateway failures propagate as errors: there is deliberately NO automatic
 * fallback to the legacy path.
 */
export function createAgentModel(cfg: AIConnectionConfig): LanguageModel {
	if (isLegacyAgentTransport()) return createLanguageModel(cfg);
	return createGatewayModel({
		providerId: cfg.id,
		baseUrl: cfg.baseUrl || undefined,
		model: cfg.model,
		headers: cfg.headers,
	});
}
