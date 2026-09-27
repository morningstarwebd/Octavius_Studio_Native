/**
 * Agent-model transport selection (Phase 3).
 *
 * - Default: "gateway" — Agent X talks to the Rust AI Gateway, which owns
 *   the single LLM credential (Windows Credential Manager / session memory).
 * - "legacy": the old JS provider client that carries `cfg.apiKey` in the
 *   WebView. Available ONLY as an explicit developer opt-in via localStorage
 *   (`octavius.ai.transport = "legacy"`, set by hand in devtools). App code
 *   never sets this flag, and no code path sets it automatically.
 *
 * Hard rule: NEVER fall back silently. If the gateway fails, the error
 * propagates to the caller (the user sees "AI service unavailable") — the
 * app must not respond by routing the API key through the WebView again.
 * Unknown / invalid flag values resolve to "gateway".
 */

export type AIAgentTransport = "gateway" | "legacy";

const TRANSPORT_FLAG_KEY = "octavius.ai.transport";

export function resolveAgentTransport(): AIAgentTransport {
	try {
		if (
			typeof localStorage !== "undefined" &&
			localStorage.getItem(TRANSPORT_FLAG_KEY) === "legacy"
		) {
			return "legacy";
		}
	} catch {
		// Storage unavailable (SSR, tests, locked-down WebView) -> gateway.
	}
	return "gateway";
}

export function isLegacyAgentTransport(): boolean {
	return resolveAgentTransport() === "legacy";
}
