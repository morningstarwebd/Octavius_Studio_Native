import type { LanguageModel } from "ai";
import { createGatewayModel } from "./gateway/gateway-model";
import type { AIConnectionConfig } from "./types";

/**
 * Phase 5: the ONLY model factory Agent X uses. Traffic always goes through
 * the Rust AI Gateway, which owns the single LLM credential — `cfg` carries
 * provider/model/endpoint only, never key material.
 *
 * The old JS provider client (key-in-WebView fetch, /api/ai-proxy relay) is
 * deleted. Gateway failures propagate as errors; there is no fallback path.
 */
export function createAgentModel(cfg: AIConnectionConfig): LanguageModel {
	return createGatewayModel({
		providerId: cfg.id,
		baseUrl: cfg.baseUrl || undefined,
		model: cfg.model,
		headers: cfg.headers,
	});
}
