/**
 * Session usage ledger (tokens, cost, steps) — in-memory, never persisted.
 * Costs are derived from the model capability registry when pricing is known;
 * unknown pricing yields null so the UI can show tokens-only.
 */
import { create } from "zustand";
import { estimateCostUsd, getModelCapabilities } from "./model-capabilities";

export interface UsageSample {
	inputTokens: number;
	outputTokens: number;
	steps: number;
}

interface UsageState {
	session: UsageSample;
	lastRun: UsageSample | null;
	lastRunModel: string | null;
	bump: number;
	recordStep: (inputTokens: number, outputTokens: number) => void;
	endRun: (model: string | null, runUsage: UsageSample) => void;
	reset: () => void;
}

export const useUsageStore = create<UsageState>((set) => ({
	session: { inputTokens: 0, outputTokens: 0, steps: 0 },
	lastRun: null,
	lastRunModel: null,
	bump: 0,
	recordStep: (inputTokens, outputTokens) =>
		set((s) => ({
			session: {
				inputTokens: s.session.inputTokens + inputTokens,
				outputTokens: s.session.outputTokens + outputTokens,
				steps: s.session.steps + 1,
			},
			bump: s.bump + 1,
		})),
	endRun: (model, runUsage) =>
		set((s) => ({
			lastRun: runUsage,
			lastRunModel: model,
			bump: s.bump + 1,
			session: s.session,
		})),
	reset: () =>
		set({
			session: { inputTokens: 0, outputTokens: 0, steps: 0 },
			lastRun: null,
			bump: 0,
		}),
}));

export function recordUsageStep(
	model: string | null,
	inputTokens: number,
	outputTokens: number,
): void {
	useUsageStore.getState().recordStep(inputTokens, outputTokens);
	void model;
}

/** Known-pricing cost estimate; null when the model's pricing is unknown. */
export function estimateSessionCostUsd(
	model: string | null,
	usage: UsageSample,
): number | null {
	if (!model) return null;
	const caps = getModelCapabilities(model);
	return estimateCostUsd(caps, usage.inputTokens, usage.outputTokens);
}

export function formatTokens(n: number): string {
	if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
	if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
	return String(n);
}

export function formatCost(cost: number | null): string {
	if (cost == null) return "—";
	if (cost < 0.01) return `$${cost.toFixed(4)}`;
	return `$${cost.toFixed(2)}`;
}
