import { zodSchema } from "ai";
import type { z } from "zod";

export type AIProviderId =
	| "opencode"
	| "openrouter"
	| "openai"
	| "anthropic"
	| "google"
	| "ollama"
	| "custom";

/**
 * How model traffic leaves the app:
 * - "browser": direct fetch from the browser. Only for providers VERIFIED to
 *   send permissive CORS headers (probed: OpenRouter 204 + ACAO:*, OpenAI 200
 *   + ACAO echo, Ollama localhost with OLLAMA_ORIGINS configured).
 * - "relay": provider is probe-confirmed to block browser CORS (OpenCode Zen
 *   returns 404 on OPTIONS preflight with no ACAO headers). Requests are
 *   forwarded verbatim through the stateless /api/ai-proxy route.
 * Never flip a provider to "relay" without an actual failed CORS probe.
 */
export type AITransport = "browser" | "relay";

export interface AIProviderPreset {
	id: AIProviderId;
	label: string;
	defaultBaseUrl: string;
	requiresApiKey: boolean;
	defaultModel?: string;
	/** Where to obtain an API key, shown as a link in the settings dialog. */
	keyUrl?: string;
	/** Short setup hint shown in the dialog. */
	hint?: string;
	/** Whether to attempt fetching /models for model discovery. */
	supportsModelDiscovery: boolean;
	/** Restrict discovery to model ids this client can actually speak.
	 * For OpenCode Zen, /models returns 63 models but only the /chat/completions
	 * family works with the openai-compatible client (GPT -> /responses,
	 * Claude/Qwen -> /messages, Gemini -> Google protocol). Extended only after
	 * verifying a model's protocol in the official docs. Deprecated models
	 * (glm-5, kimi-k2.5, minimax-m2.5) are excluded. Anthropic/Google presets
	 * point at their OFFICIAL OpenAI-compatible endpoints, so their full model
	 * families speak the protocol this client uses (no allowlist needed).
	 */
	supportedModels?: string[];
	transport: AITransport;
}

/**
 * OpenCode Zen models served over POST /zen/v1/chat/completions — the only
 * protocol this OpenAI-compatible client speaks. Order = curated UX order
 * (strong paid models first, free fleet last).
 * NOTE: Keep this list in sync with /v1/models discovery; discoverModels() now
 * shows ALL returned models (allowlist only controls sort priority), so new free
 * models appear automatically even if not yet listed here.
 */
const OPENCODE_CHAT_COMPLETIONS_MODELS = [
	"glm-5.2",
	"glm-5.1",
	"kimi-k3",
	"kimi-k2.7-code",
	"kimi-k2.6",
	"minimax-m3",
	"minimax-m2.7",
	"deepseek-v4-pro",
	"deepseek-v4-flash",
	"deepseek-v4-flash-free",
	"big-pickle",
	"mimo-v2.5-free",
	"hy3-free",
	"nemotron-3-ultra-free",
	"nemotron-3.5-lightning-free",
	// Keep free fleet discoverable even if provider renames/adds ids:
	// allowlist is now advisory (sort priority), not a hard filter.
] as const;

export interface AIConnectionConfig {
	id: AIProviderId;
	label: string;
	baseUrl: string;
	/**
	 * Phase 4: REMOVED from app state. The vault (Rust) owns the credential;
	 * the UI submits it write-only via `gatewayConfigure` and never reads it
	 * back. This optional remnant exists solely for the Phase 3 dev-only legacy
	 * fallback and is deleted with it in Phase 5. Do not set from app code.
	 * @deprecated Dev-only legacy fallback. Deleted in Phase 5.
	 */
	apiKey?: string;
	model: string;
	headers?: Record<string, string>;
	/** Copied from the preset; "relay" routes traffic through /api/ai-proxy. */
	transport?: AITransport;
}

export const PROVIDER_PRESETS: Record<AIProviderId, AIProviderPreset> = {
	opencode: {
		id: "opencode",
		label: "OpenCode",
		// Official Zen OpenAI-compatible endpoint (docs: opencode.ai/docs/zen).
		// Only the chat-completions model family works here (glm, kimi, deepseek,
		// minimax, free models); GPT models use /zen/v1/responses and Claude/Qwen
		// use /zen/v1/messages — different protocols this client does not speak.
		defaultBaseUrl: "https://opencode.ai/zen/v1",
		requiresApiKey: true,
		defaultModel: "big-pickle",
		keyUrl: "https://opencode.ai/auth",
		hint: "Paste your OpenCode Zen API key. Free fleet (big-pickle, *-free) is shared and rate-limited (often 5 req/min) — one Test + one agent call can already hit 429. If you see Rate limit/No output, wait 60s or switch to a paid model (deepseek-v4-flash, glm-5.2, minimax-m2.7). Browser tasks need 8–12 steps, so paid models are strongly recommended.",
		supportsModelDiscovery: true,
		supportedModels: [...OPENCODE_CHAT_COMPLETIONS_MODELS],
		// Probe-confirmed CORS blocker: OPTIONS /zen/v1/chat/completions -> 404
		// with no Access-Control-Allow-Origin. Must go through the relay.
		transport: "relay",
	},
	openrouter: {
		id: "openrouter",
		label: "OpenRouter",
		defaultBaseUrl: "https://openrouter.ai/api/v1",
		requiresApiKey: true,
		keyUrl: "https://openrouter.ai/settings/keys",
		hint: "Paste your OpenRouter key. Works directly from the browser.",
		supportsModelDiscovery: true,
		// Probe-confirmed: OPTIONS -> 204 with Access-Control-Allow-Origin: *.
		transport: "browser",
	},
	openai: {
		id: "openai",
		label: "OpenAI",
		defaultBaseUrl: "https://api.openai.com/v1",
		requiresApiKey: true,
		keyUrl: "https://platform.openai.com/api-keys",
		hint: "Paste your OpenAI key. Works directly from the browser.",
		supportsModelDiscovery: true,
		// Probe-confirmed: OPTIONS -> 200 with Access-Control-Allow-Origin echo.
		transport: "browser",
	},
	ollama: {
		id: "ollama",
		label: "Ollama",
		defaultBaseUrl: "http://localhost:11434/v1",
		requiresApiKey: false,
		hint: "Local Ollama. Start it with OLLAMA_ORIGINS=http://localhost:3000 so the browser may call it.",
		supportsModelDiscovery: true,
		transport: "browser",
	},
	// ── OpenAI-compatible protocol endpoints ──────────────────────────────────
	// Anthropic and Google both expose official OpenAI-compatible surfaces, so
	// the same openai-compatible client speaks to them with zero new protocol
	// code. Both are vision-capable model families (see model-capabilities.ts).
	anthropic: {
		id: "anthropic",
		label: "Anthropic",
		// Official OpenAI SDK compatibility layer (docs: docs.anthropic.com →
		// "OpenAI SDK compatibility"). Chat completions + /models live under /v1/.
		defaultBaseUrl: "https://api.anthropic.com/v1",
		requiresApiKey: true,
		defaultModel: "claude-sonnet-4-5",
		keyUrl: "https://console.anthropic.com/settings/keys",
		hint: "Paste your Anthropic key. Uses Anthropic's official OpenAI-compatible endpoint. Vision-capable (frame inspection works).",
		supportsModelDiscovery: true,
		transport: "relay",
	},
	google: {
		id: "google",
		label: "Google AI",
		// Official Gemini OpenAI-compatible surface
		// (docs: ai.google.dev/gemini-api/docs/openai).
		defaultBaseUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
		requiresApiKey: true,
		defaultModel: "gemini-2.5-flash",
		keyUrl: "https://aistudio.google.com/apikey",
		hint: "Paste your Google AI Studio key. Uses Gemini's OpenAI-compatible endpoint. Vision-capable (frame inspection works).",
		supportsModelDiscovery: true,
		transport: "browser",
	},
	custom: {
		id: "custom",
		label: "Custom (OpenAI-compatible)",
		defaultBaseUrl: "",
		requiresApiKey: false,
		hint: "Any OpenAI-compatible endpoint: base URL + key + model.",
		supportsModelDiscovery: true,
		transport: "browser",
	},
};

export const PROVIDER_LIST: AIProviderPreset[] =
	Object.values(PROVIDER_PRESETS);

export function makeConnectionFromPreset(
	id: AIProviderId,
	overrides: Partial<AIConnectionConfig> = {},
): AIConnectionConfig {
	const preset = PROVIDER_PRESETS[id];
	return {
		id,
		label: preset.label,
		baseUrl: overrides.baseUrl ?? preset.defaultBaseUrl,
		model: overrides.model ?? preset.defaultModel ?? "",
		headers: overrides.headers,
		transport: overrides.transport ?? preset.transport,
	};
}

/** Build a minimal Vercel-style zod schema wrapper (keeps AI SDK coupling in one place). */
export function schema<T extends z.ZodTypeAny>(zod: T) {
	return zodSchema(zod);
}
