/**
 * Agent-model transport (Phase 5).
 *
 * There is exactly one transport: the Rust AI Gateway. The Phase 3
 * dev-only legacy fallback is deleted — the key-in-WebView path must not
 * exist even as an option. This module remains as the documented home of
 * that decision (and of the no-silent-fallback rule) so a fallback is never
 * reintroduced casually.
 */

export type AIAgentTransport = "gateway";

export function resolveAgentTransport(): AIAgentTransport {
	return "gateway";
}

export function isLegacyAgentTransport(): boolean {
	return false;
}
