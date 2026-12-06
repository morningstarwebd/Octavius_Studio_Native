import {
	type GatewayAgentProbeReport,
	type GatewayAgentProbeSteps,
	type GatewayConnectionTest,
	type GatewayTransport,
	gatewayAgentProbe,
	gatewayDiscover,
	gatewayTest,
	nativeTransport,
} from "./gateway/gateway-client";
import {
	getToolSupport,
	setToolSupport,
} from "./runtime/model-capabilities";
import { redactSecrets } from "./security/credentials";
import type { AIConnectionConfig } from "./types";

/**
 * CONFORMANCE LADDER — the acceptance gate, not just tests. Each rung maps
 * to exactly one probe; a failure names its rung so debugging starts in the
 * right layer instead of a generic "connection error":
 * - L0 provider connection + L1 text generation + L2 streaming shape =
 *   `probeTransportParity` (no-tools "Say OK"; streaming shape is covered
 *   because the gateway parses it identically for every call).
 * - L3 tool calling (one minimal tool) = `probeAgentPath` turn 1
 *   (`ping_tool` + `done(tool_calls)` round-trip in turn 2).
 * - L4 ToolLoopAgent and up (editor/browser/media tools) = live agent runs
 *   with the capability planner; L2-green/L3-red means exactly one place
 *   to look (tool support), never the transport.
 */
export const CONFORMANCE_LADDER = [
	{ rung: "L0", name: "provider connection", probe: "probeTransportParity" },
	{ rung: "L1", name: "text generation", probe: "probeTransportParity" },
	{ rung: "L2", name: "streaming", probe: "probeTransportParity" },
	{ rung: "L3", name: "tool calling", probe: "probeAgentPath" },
	{ rung: "L4+", name: "agent + editor/browser/media", probe: "live run" },
] as const;

export interface ModelDiscoveryResult {
	models: string[];
	/** Human-readable, credential-free failure reason (discovery failed). */
	error?: string;
	/** True when the provider answered with any HTTP status (host reachable). */
	reachable?: boolean;
}

/**
 * Phase 5: model discovery runs through the Rust AI Gateway
 * (`octavius_ai_discover`), which attaches the vault credential server-side.
 * The browser never sees or sends the key. `signal` only honors a
 * pre-aborted signal — gateway IPC itself has no abort channel.
 */
export async function listModels(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<ModelDiscoveryResult> {
	if (!cfg.baseUrl) return { models: [], error: "Base URL is required." };
	if (signal?.aborted) return { models: [], error: "Cancelled." };

	let models: string[] | null;
	try {
		models = await gatewayDiscover(cfg.id, cfg.baseUrl, transport);
	} catch (err) {
		return {
			models: [],
			error: redactSecrets(err instanceof Error ? err.message : String(err)),
		};
	}
	if (!models) {
		return {
			models: [],
			error: "Native AI gateway is unavailable (not running under Tauri).",
		};
	}
	return { models, reachable: true };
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
	category?:
		| "ok"
		| "auth"
		| "ratelimit"
		| "model"
		| "network"
		| "provider"
		| "configuration"
		| "empty"
		| "cancelled";
	/** REAL retry_after_secs from the gateway (null when the provider sent none). Never synthesized. */
	retryAfterSecs?: number;
	/** Machine-readable subtitle for toasts (code / step / HTTP status). */
	detail?: string;
	status?: number | null;
}

/**
 * Phase 5: connectivity + readiness check runs through the Rust AI Gateway
 * (`octavius_ai_test`) — a real minimal inference against the SELECTED model
 * with the vault credential. No key material in JS.
 */
export async function testConnection(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<ConnectionTestResult> {
	if (!cfg.baseUrl) {
		return { ok: false, error: "Base URL is required." };
	}
	if (!cfg.model) {
		return { ok: false, error: "A model name is required to test." };
	}
	if (signal?.aborted) {
		return { ok: false, error: "Cancelled.", category: "network" };
	}

	let probe: GatewayConnectionTest | null;
	try {
		probe = await gatewayTest(cfg.id, cfg.model, cfg.baseUrl, transport);
	} catch (err) {
		return {
			ok: false,
			error: redactSecrets(err instanceof Error ? err.message : String(err)),
			category: "network",
		};
	}
	if (!probe) {
		return {
			ok: false,
			error: "Native AI gateway is unavailable (not running under Tauri).",
			category: "network",
		};
	}
	if (probe.rate_limited) {
		const retryAfterSecs =
			typeof probe.retry_after_secs === "number" &&
			Number.isFinite(probe.retry_after_secs)
				? probe.retry_after_secs
				: undefined;
		const status =
			typeof probe.status === "number" && Number.isFinite(probe.status)
				? probe.status
				: undefined;
		return {
			ok: true,
			rateLimited: true,
			modelResponding: false,
			category: "ratelimit",
			// Never synthesize generic copy when the gateway sent a real message.
			warning: probe.message ?? undefined,
			...(retryAfterSecs !== undefined ? { retryAfterSecs } : {}),
			...(status !== undefined ? { status } : {}),
			detail: [
				"ratelimit",
				...(status !== undefined ? [`HTTP ${status}`] : []),
				...(retryAfterSecs !== undefined
					? [`retry in ${retryAfterSecs}s`]
					: []),
			].join(" · "),
		};
	}
	if (!probe.ok) {
		const rawCategory = probe.category;
		const category =
			rawCategory === "auth" ||
			rawCategory === "ratelimit" ||
			rawCategory === "model" ||
			rawCategory === "network" ||
			rawCategory === "provider" ||
			rawCategory === "configuration" ||
			rawCategory === "empty" ||
			rawCategory === "cancelled"
				? rawCategory
				: ("provider" as const);
		const retryAfterSecs =
			typeof probe.retry_after_secs === "number" &&
			Number.isFinite(probe.retry_after_secs)
				? probe.retry_after_secs
				: undefined;
		const status =
			typeof probe.status === "number" && Number.isFinite(probe.status)
				? probe.status
				: undefined;
		return {
			ok: false,
			// Never synthesize generic copy when a real message exists.
			error: probe.message ?? "Connection failed.",
			category,
			...(retryAfterSecs !== undefined ? { retryAfterSecs } : {}),
			...(status !== undefined ? { status } : {}),
			detail: [
				category,
				...(status !== undefined ? [`HTTP ${status}`] : []),
				...(retryAfterSecs !== undefined
					? [`retry in ${retryAfterSecs}s`]
					: []),
			].join(" · "),
		};
	}
	return { ok: true, modelResponding: true, category: "ok" };
}

/** Exposed for layered error reporting that must never leak secrets. */
export function safeErrorMessage(err: unknown): string {
	const raw = err instanceof Error ? err.message : String(err);
	return redactSecrets(raw);
}

export interface TransportParityResult {
	ok: boolean;
	error?: string;
	/** Coarse category so the UI can distinguish failure modes. */
	category?: ConnectionTestResult["category"];
	/** Provider answered but the selected model is rate-limited (HTTP 429). */
	rateLimited?: boolean;
	/** REAL retry_after_secs from the gateway (absent when the provider sent none). */
	retryAfterSecs?: number;
	/** Machine-readable subtitle for toasts (category / HTTP status / retry). */
	detail?: string;
}

/**
 * Step 1 of the acceptance sequence: MINIMAL transport conformance.
 * Same provider + same model + same vault credential, NO tools, "Say OK".
 * Success proves provider transport works and separates it from the Agent X
 * harness (planner + tools), which is probed separately by `probeAgentPath`.
 * A 401/404/429 here keeps its own classification — it is never converted
 * into AI_EMPTY_RESPONSE.
 */
export async function probeTransportParity(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<TransportParityResult> {
	const res = await testConnection(cfg, signal, transport);
	if (res.ok && !res.rateLimited) return { ok: true, category: "ok" };
	return {
		ok: false,
		// Never synthesize generic copy when the gateway sent a real message.
		error:
			res.warning ??
			res.error ??
			"Transport parity failed: the provider did not answer the no-tools probe.",
		category: res.category,
		rateLimited: res.rateLimited,
		...(res.retryAfterSecs !== undefined
			? { retryAfterSecs: res.retryAfterSecs }
			: {}),
		...(res.detail ? { detail: res.detail } : {}),
	};
}

export interface AgentProbeResult {
	ok: boolean;
	error?: string;
	/** Per-step outcome of the two-turn probe (stream/tool_call/tool_exec/round_trip/final_text). */
	steps?: GatewayAgentProbeSteps;
	latencyMs?: number;
	/** Which probe step failed (`stream` | `tool_call` | `tool_exec` | `round_trip` | `final_text`). */
	errorStep?: GatewayAgentProbeReport["error_step"];
	/** Provider answered but is rate-limited (HTTP 429 surfaced mid-probe). */
	rateLimited?: boolean;
	/** REAL retry_after_secs from the gateway (absent when the provider sent none). */
	retryAfterSecs?: number;
	/** Machine-readable subtitle for toasts (`CODE · step <step> · HTTP <status>`). */
	detail?: string;
	category?: ConnectionTestResult["category"];
}

/**
 * P0-B: agent-path readiness runs the REAL agent contract server-side
 * (`octavius_ai_stream_probe`): streaming + tool-call emission + local
 * side-effect-free ping execution + tool-result round-trip + final text.
 * A passing result proves Agent X can complete a tool loop, not just that
 * the provider credential works (which is all `testConnection` proves).
 */
/** AX-8: a promise that rejects when the signal aborts (probe race). */
function abortRejection(signal: AbortSignal): Promise<never> {
	return new Promise((_, reject) => {
		if (signal.aborted) {
			reject(new DOMException("Aborted", "AbortError"));
			return;
		}
		signal.addEventListener(
			"abort",
			() => reject(new DOMException("Aborted", "AbortError")),
			{ once: true },
		);
	});
}

export async function probeAgentPath(
	cfg: AIConnectionConfig,
	signal?: AbortSignal,
	transport: GatewayTransport = nativeTransport,
): Promise<AgentProbeResult> {
	if (!cfg.baseUrl) {
		return { ok: false, error: "Base URL is required." };
	}
	if (!cfg.model) {
		return { ok: false, error: "A model name is required to test." };
	}
	if (signal?.aborted) {
		return { ok: false, error: "Cancelled." };
	}

	let report: GatewayAgentProbeReport | null;
	try {
		const probing = gatewayAgentProbe(cfg.id, cfg.model, cfg.baseUrl, transport);
		// AX-8: the probe is two full provider round-trips; without this race
		// a Stop during prepareStep could not interrupt it. The underlying
		// invoke is not abortable from here (the race frees the caller; the
		// Rust-side stream keeps its own bounded budgets and finishes alone).
		report = signal
			? await Promise.race([probing, abortRejection(signal)])
			: await probing;
	} catch (err) {
		if (signal?.aborted) return { ok: false, error: "Cancelled." };
		return { ok: false, error: safeErrorMessage(err) };
	}
	if (!report) {
		return {
			ok: false,
			error: "Native AI gateway is unavailable (not running under Tauri).",
		};
	}
	// P1: the probe is also the tool-capability oracle — but ONLY once the
	// stream step passes. A stream failure says nothing about tools and must
	// not poison the cache; tool_call=true proves function-calling, and a
	// failure AT the tool_call step proves its absence. The planner consumes
	// this session cache before attaching tools — no more attach-then-400.
	if (report.steps.stream) {
		setToolSupport(cfg.id, cfg.model, report.steps.tool_call);
	}
	if (report.ok) {
		return { ok: true, steps: report.steps, latencyMs: report.latency_ms };
	}
	const code = report.error_code ?? "AI_PROVIDER";
	const step = report.error_step ?? undefined;
	const status =
		typeof report.status === "number" && Number.isFinite(report.status)
			? report.status
			: undefined;
	const retryAfterSecs =
		typeof report.retry_after_secs === "number" &&
		Number.isFinite(report.retry_after_secs)
			? report.retry_after_secs
			: undefined;
	// Prefer the gateway's real error_message; only fall back to a minimal
	// step+code label when it sent none. Never synthesize generic advice copy.
	const realMessage =
		typeof report.error_message === "string" &&
		report.error_message.trim().length > 0
			? report.error_message
			: null;
	const detail = [
		code,
		...(step ? [`step ${step}`] : []),
		...(status !== undefined ? [`HTTP ${status}`] : []),
		...(retryAfterSecs !== undefined ? [`retry in ${retryAfterSecs}s`] : []),
	].join(" · ");
	const base = {
		steps: report.steps,
		latencyMs: report.latency_ms,
		errorStep: step,
		...(retryAfterSecs !== undefined ? { retryAfterSecs } : {}),
		detail,
	};
	if (code === "AI_RATELIMIT" || code === "AI_RATE_LIMIT") {
		return {
			ok: false,
			...base,
			rateLimited: true,
			category: "ratelimit" as const,
			error:
				realMessage ??
				`Agent path rate-limited at step "${step ?? "unknown"}".`,
		};
	}
	return {
		ok: false,
		...base,
		error:
			realMessage ??
			`Agent path failed at step "${step ?? "unknown"}" (${code}).`,
	};
}

/** Injection seam so the readiness gate is testable without a live gateway. */
export interface AgentPathProbeDeps {
	probe?: (
		cfg: AIConnectionConfig,
		signal?: AbortSignal,
		transport?: GatewayTransport,
	) => Promise<AgentProbeResult>;
}

/**
 * INVARIANT C + D: automatic, silent agent-path readiness.
 *
 * The user never runs a probe and never sees a diagnostics screen. When a
 * provider/model pair is unknown, this establishes L3 (tool calling) once,
 * caches the verdict, and lets the run proceed. A transport failure throws
 * (it says nothing about tool support and must not poison the cache); a
 * tool-capability failure resolves to `false` so the caller can fall back to
 * plain chat with a natural-language explanation.
 *
 * `probeAgentPath` returns `AgentProbeResult` with `steps` directly on the
 * result — there is no nested `report` wrapper.
 */
export async function ensureAgentPathProbed(
	cfg: AIConnectionConfig,
	deps: AgentPathProbeDeps = {},
	signal?: AbortSignal,
): Promise<boolean> {
	const cached = getToolSupport(cfg.id, cfg.model);
	if (cached !== null) return cached;

	const probe = deps.probe ?? probeAgentPath;
	const res = await probe(cfg, signal);

	if (!res.steps?.stream) {
		throw new Error(
			res.error ?? res.detail ?? "Agent transport failed before tool calling.",
		);
	}

	return res.steps.tool_call === true;
}
