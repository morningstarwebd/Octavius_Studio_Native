import type { LanguageModel } from "ai";
import { createGatewayModel } from "./gateway/gateway-model";
import { type AIConnectionConfig, validateProviderSnapshot } from "./types";

/**
 * Phase 5: the ONLY model factory Agent X uses. Traffic always goes through
 * the Rust AI Gateway, which owns the single LLM credential — `cfg` carries
 * provider/model/endpoint only, never key material.
 *
 * The old JS provider client (key-in-WebView fetch, /api/ai-proxy relay) is
 * deleted. Gateway failures propagate as errors; there is no fallback path.
 *
 * Layer 3 of the provider-snapshot contract: an invalid (providerId, baseUrl)
 * tuple is LOUDLY rejected here (AI_CONFIGURATION_ERROR) rather than silently
 * repaired — silent repair would hide the state bug. The Rust gateway
 * independently re-enforces the same invariant (Layer 4, AI_BASE_URL_MISMATCH).
 */
export function createAgentModel(cfg: AIConnectionConfig): LanguageModel {
	const snapshotError = validateProviderSnapshot(cfg.id, cfg.baseUrl);
	if (snapshotError) {
		throw new Error(
			`AI_CONFIGURATION_ERROR: refusing to build a model for an invalid provider snapshot. ${snapshotError.message}`,
		);
	}
	return createGatewayModel({
		providerId: cfg.id,
		baseUrl: cfg.baseUrl || undefined,
		model: cfg.model,
		headers: cfg.headers,
	});
}
