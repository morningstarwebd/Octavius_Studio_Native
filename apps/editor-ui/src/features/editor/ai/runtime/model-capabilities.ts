/**
 * Model capability registry — vision, context window, pricing.
 *
 * Provider-agnostic: capabilities are derived from model-id patterns, so any
 * provider (OpenCode, OpenRouter, OpenAI, Ollama, Anthropic, Google, custom)
 * gets sensible defaults. Vision is NEVER mandatory — tools that need vision
 * check `hasVisionCapability` first and degrade with an explicit message.
 */

export interface ModelCapabilities {
	vision: boolean;
	/** Approximate context window in tokens (null = unknown). */
	contextWindow: number | null;
	/** USD per 1M input/output tokens (null = unknown). */
	inputPricePerM: number | null;
	outputPricePerM: number | null;
	reasoning: boolean;
}

const UNKNOWN: ModelCapabilities = {
	vision: false,
	contextWindow: null,
	inputPricePerM: null,
	outputPricePerM: null,
	reasoning: false,
};

/** Pattern table evaluated in order; first match wins. */
const MODEL_PATTERNS: Array<{
	test: RegExp;
	caps: Partial<ModelCapabilities>;
}> = [
	// Google Gemini — all Gemini models are multimodal (vision).
	{
		test: /gemini/i,
		caps: {
			vision: true,
			contextWindow: 1_000_000,
			inputPricePerM: 1.25,
			outputPricePerM: 5,
			reasoning: true,
		},
	},
	// Anthropic Claude (3+ family, all vision-capable).
	{
		test: /claude-(3|4|sonnet|opus|haiku)/i,
		caps: {
			vision: true,
			contextWindow: 200_000,
			inputPricePerM: 3,
			outputPricePerM: 15,
			reasoning: true,
		},
	},
	{ test: /claude/i, caps: { vision: true, contextWindow: 200_000 } },
	// OpenAI vision-capable families.
	{
		test: /gpt-4o|gpt-4\.1|gpt-5|chatgpt-4o|o[134](-|$)/i,
		caps: { vision: true, contextWindow: 128_000, reasoning: true },
	},
	{ test: /gpt-4\.1-mini/i, caps: { vision: true, contextWindow: 1_000_000 } },
	// Explicit vision-tagged ids (any provider).
	{ test: /vision|-vl|omni|4v\b/i, caps: { vision: true } },
	// GLM family: known ids.
	{ test: /glm-4\.?[56]?v/i, caps: { vision: true, contextWindow: 128_000 } },
	{
		test: /glm-5\.2|glm-5\.1|glm-5/i,
		caps: { contextWindow: 128_000, reasoning: true },
	},
	{ test: /glm/i, caps: { contextWindow: 128_000 } },
	{ test: /kimi/i, caps: { contextWindow: 200_000 } },
	{ test: /deepseek/i, caps: { contextWindow: 128_000, reasoning: true } },
	{ test: /minimax/i, caps: { contextWindow: 200_000 } },
	{ test: /llama-4|llama-3\.2-9[0b]|pixtral/i, caps: { vision: true } },
	{ test: /qwen.*(vl|omni)/i, caps: { vision: true } },
	{ test: /o1|o3|o4|r1|reason/i, caps: { reasoning: true } },
];

export function getModelCapabilities(
	modelId: string | null | undefined,
): ModelCapabilities {
	if (!modelId) return UNKNOWN;
	for (const { test, caps } of MODEL_PATTERNS) {
		if (test.test(modelId)) {
			return { ...UNKNOWN, ...caps };
		}
	}
	return UNKNOWN;
}

export function hasVisionCapability(
	modelId: string | null | undefined,
): boolean {
	return getModelCapabilities(modelId).vision;
}

/** The exact user-facing message when a vision action hits a non-vision model. */
export function visionUnavailableMessage(
	modelId: string | null | undefined,
): string {
	const m = modelId?.trim() || "the configured model";
	return `The configured model "${m}" does not have vision capability, so it cannot visually inspect frames. Switch to a vision-capable model (e.g. a Gemini, GPT-4o/4.1, or Claude model) via /model and retry. Frame inspection is optional — all non-visual tools remain fully available.`;
}

export function estimateCostUsd(
	caps: ModelCapabilities,
	inputTokens: number,
	outputTokens: number,
): number | null {
	if (caps.inputPricePerM == null || caps.outputPricePerM == null) return null;
	return (
		(inputTokens / 1_000_000) * caps.inputPricePerM +
		(outputTokens / 1_000_000) * caps.outputPricePerM
	);
}

/** Rough token estimate (chars/4) for context budgeting when no tokenizer is wired. */
export function estimateTokens(text: string): number {
	return Math.ceil(text.length / 4);
}

/**
 * Per-session tool-calling support: provider + model → supported?
 * Written by the agent-path probe (`probeAgentPath`) and by observed
 * tool-shape rejections (HTTP 400 naming tools/functions); read by the
 * planner BEFORE tools are attached so a known tool-less model never gets
 * a 150-tool payload. `null` = unknown (attach normally). Invalidated by
 * model/provider change implicitly (key includes both); cleared in tests.
 */
const toolSupportCache = new Map<string, boolean>();

function toolSupportKey(
	provider: string | null | undefined,
	model: string | null | undefined,
): string {
	return `${(provider ?? "").trim().toLowerCase()}\n${(model ?? "").trim().toLowerCase()}`;
}

export function getToolSupport(
	provider: string | null | undefined,
	model: string | null | undefined,
): boolean | null {
	if (!provider?.trim() || !model?.trim()) return null;
	const hit = toolSupportCache.get(toolSupportKey(provider, model));
	return hit ?? null;
}

export function setToolSupport(
	provider: string | null | undefined,
	model: string | null | undefined,
	supported: boolean,
): void {
	if (!provider?.trim() || !model?.trim()) return;
	toolSupportCache.set(toolSupportKey(provider, model), supported);
}

/** Test-only reset (the cache is session-scoped in production). */
export function clearToolSupportCache(): void {
	toolSupportCache.clear();
}
