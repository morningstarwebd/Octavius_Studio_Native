import type { AIConnectionConfig } from "../types";
import {
	type AgentPathProbeDeps,
	ensureAgentPathProbed,
} from "../provider-registry";
import { getToolSupport } from "./model-capabilities";

/**
 * Agent readiness — the automatic, silent capability gate (locked plan 02.2).
 *
 * Product contract: the user never configures the agent. What this module
 * decides is only WHETHER the currently selected model can call tools:
 *
 *   unknown model  → probe once (cached per provider+model) → decide
 *   tool-capable   → run the agent with tools
 *   tool-less      → run as plain chat; the caller explains in natural
 *                    language instead of showing a diagnostic screen
 *   transport down → surface the real error; never silently degrade
 */
export type AgentReadiness =
	| { ready: true; toolSupport: true }
	| { ready: true; toolSupport: false }
	| { ready: false; toolSupport: null; error: string };

export async function resolveAgentReadiness(
	cfg: AIConnectionConfig | null,
	deps: AgentPathProbeDeps = {},
	signal?: AbortSignal,
): Promise<AgentReadiness> {
	if (!cfg) return { ready: false, toolSupport: null, error: "No provider connected." };

	// Fast path: a verdict already exists for this provider+model.
	const cached = getToolSupport(cfg.id, cfg.model);
	if (cached !== null) {
		return { ready: true, toolSupport: cached };
	}

	try {
		const supported = await ensureAgentPathProbed(cfg, deps, signal);
		return { ready: true, toolSupport: supported };
	} catch (err) {
		// A transport/stream failure says nothing about tool support: do not
		// write a `false` verdict, just report the real reason.
		const raw = err instanceof Error ? err.message : String(err);
		return { ready: false, toolSupport: null, error: raw };
	}
}
