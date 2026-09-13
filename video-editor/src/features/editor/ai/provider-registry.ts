import type { AIConnectionConfig } from "./types";
import { PROVIDER_PRESETS } from "./types";
import { redactSecrets } from "./security/credentials";
import { providerRequestUrl, describeNetworkFailure, transportFor } from "./model-client";

export interface ModelDiscoveryResult {
  models: string[];
  /** Human-readable, credential-free failure reason (discovery failed). */
  error?: string;
  /** True when the provider answered with any HTTP status (host reachable). */
  reachable?: boolean;
}

/** Extract a short, safe message from an error response body (no secrets). */
async function extractBodyMessage(res: Response): Promise<string> {
  try {
    const text = await res.text();
    if (!text) return "";
    try {
      const json = JSON.parse(text) as {
        error?: { message?: string } | string;
        message?: string;
        detail?: string;
      };
      const msg =
        typeof json.error === "string"
          ? json.error
          : json.error?.message ?? json.message ?? json.detail;
      if (typeof msg === "string" && msg.trim()) return ` — ${msg.trim().slice(0, 200)}`;
    } catch {
      // Not JSON; fall through to raw snippet.
    }
    return ` — ${text.trim().slice(0, 200)}`;
  } catch {
    return "";
  }
}

/**
 * Fetch the model list from an OpenAI-compatible /models endpoint.
 * Reports failures honestly (with the transport-aware network hint) instead of
 * silently returning an empty list.
 */
export async function listModels(
  cfg: AIConnectionConfig,
  signal?: AbortSignal,
): Promise<ModelDiscoveryResult> {
  if (!cfg.baseUrl) return { models: [], error: "Base URL is required." };

  const url = providerRequestUrl(cfg, "models");
  const headers: Record<string, string> = { ...(cfg.headers ?? {}) };
  if (cfg.apiKey) headers["Authorization"] = `Bearer ${cfg.apiKey}`;

  let res: Response;
  try {
    res = await fetch(url, { headers, signal });
  } catch (err) {
    return {
      models: [],
      error: redactSecrets(
        describeNetworkFailure(url, err, transportFor(cfg) === "relay"),
      ),
    };
  }

  // Any HTTP status means the host is reachable (and CORS permitted reading it).
  if (res.ok) {
    try {
      const json = (await res.json()) as { data?: Array<{ id?: string }> };
      if (!Array.isArray(json.data)) {
        return { models: [], reachable: true, error: "Unexpected /models payload." };
      }
      const models = json.data
        .map((m) => m.id)
        .filter((id): id is string => typeof id === "string");
      return { models, reachable: true };
    } catch {
      return { models: [], reachable: true, error: "Unexpected /models payload." };
    }
  }

  // Endpoint reachable but does not implement model listing.
  if (res.status === 404 || res.status === 405) {
    return { models: [], reachable: true };
  }

  const body = await extractBodyMessage(res);
  if (res.status === 401 || res.status === 403) {
    return {
      models: [],
      reachable: true,
      error: `Authentication failed (HTTP ${res.status})${redactSecrets(body)}. Check your API key.`,
    };
  }
  return {
    models: [],
    reachable: true,
    error: `Provider error (HTTP ${res.status})${redactSecrets(body)}`,
  };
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
 * Real inference probe: sends a tiny chat-completion request to the SELECTED
 * model. This is what "Test Connection" should verify — a /models listing only
 * proves the endpoint is reachable, not that the chosen model can actually
 * generate. Model discovery (listModels) stays separate.
 *
 * Uses the exact same transport the agent uses (relay rewrite for OpenCode,
 * direct for CORS-friendly providers), so the test reflects real runtime.
 */
async function runMinimalInference(
  cfg: AIConnectionConfig,
  signal?: AbortSignal,
): Promise<{ ok: boolean; status: number; category: string; error?: string }> {
  const url = providerRequestUrl(cfg, "chat/completions");
  const headers: Record<string, string> = { "Content-Type": "application/json" };
  if (cfg.apiKey) headers["Authorization"] = `Bearer ${cfg.apiKey}`;

  const body = JSON.stringify({
    model: cfg.model,
    messages: [{ role: "user", content: "Reply with the single word OK." }],
    max_tokens: 5,
    stream: false,
  });

  let res: Response;
  try {
    res = await fetch(url, { method: "POST", headers, body, signal });
  } catch (err) {
    return {
      ok: false,
      status: 0,
      category: "network",
      error: redactSecrets(
        describeNetworkFailure(url, err, transportFor(cfg) === "relay"),
      ),
    };
  }

  if (res.ok) {
    // Any 2xx means the model actually generated. We don't need to parse the
    // token; the fact it answered proves generation works.
    return { ok: true, status: 200, category: "ok" };
  }

  const bodyMsg = await extractBodyMessage(res);
  if (res.status === 401 || res.status === 403) {
    return {
      ok: false,
      status: res.status,
      category: "auth",
      error: `Authentication failed (HTTP ${res.status})${redactSecrets(bodyMsg)}. Check your API key.`,
    };
  }
  if (res.status === 404) {
    return {
      ok: false,
      status: 404,
      category: "model",
      error: `Model "${cfg.model}" was not found on this endpoint. It may use a different protocol (e.g. /responses) that this client does not speak.`,
    };
  }
  if (res.status === 429) {
    return {
      ok: true,
      status: 429,
      category: "ratelimit",
      error: `Connected to ${cfg.label}, but the selected model is currently rate-limited. Try another model or wait ~30-60s before retrying.`,
    };
  }
  if (res.status === 502 || res.status === 503 || res.status === 529) {
    return {
      ok: true,
      status: res.status,
      category: "ratelimit",
      error: `Connected to ${cfg.label}, but the selected model is temporarily overloaded (HTTP ${res.status}${redactSecrets(bodyMsg)}). This is the free fleet (e.g. nemotron) under load — try a different free model (mimo-v2.5-free, hy3-free, deepseek-v4-flash-free) or a paid model (deepseek-v4-flash, glm-5.2).`,
    };
  }
  return {
    ok: false,
    status: res.status,
    category: "provider",
    error: `Provider error (HTTP ${res.status})${redactSecrets(bodyMsg)}`,
  };
}

/**
 * Real connectivity + readiness check. Performs an actual minimal inference
 * request against the user's SELECTED model (not just a /models listing), so
 * "connected" now means "the model can generate", and a 429 is reported as a
 * distinct, actionable rate-limit state rather than a generic failure.
 */
export async function testConnection(
  cfg: AIConnectionConfig,
  signal?: AbortSignal,
): Promise<ConnectionTestResult> {
  if (!cfg.baseUrl) {
    return { ok: false, error: "Base URL is required." };
  }
  const preset = PROVIDER_PRESETS[cfg.id];
  if (preset?.requiresApiKey && !cfg.apiKey) {
    return { ok: false, error: `An API key is required for ${cfg.label}.` };
  }
  if (!cfg.model) {
    return { ok: false, error: "A model name is required to test." };
  }

  const probe = await runMinimalInference(cfg, signal);
  if (probe.category === "ratelimit") {
    return {
      ok: true,
      rateLimited: true,
      modelResponding: false,
      category: "ratelimit",
      warning: probe.error,
    };
  }
  if (!probe.ok) {
    return { ok: false, error: probe.error, category: probe.category as ConnectionTestResult["category"] };
  }
  return { ok: true, modelResponding: true, category: "ok" };
}

/** Exposed for layered error reporting that must never leak secrets. */
export function safeErrorMessage(err: unknown): string {
  const raw = err instanceof Error ? err.message : String(err);
  return redactSecrets(raw);
}
