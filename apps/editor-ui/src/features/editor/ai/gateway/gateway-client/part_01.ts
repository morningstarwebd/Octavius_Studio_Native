// Part 1 of the split module (mechanical; logic unchanged).
/**
 * gateway-client.ts — typed Tauri IPC for the Rust AI Gateway.
 *
 * Zero-dependency (no `@tauri-apps/api`): streaming rides a Channel-compatible
 * callback id registered through the same `window.__TAURI_INTERNALS__` surface
 * documented in `bridge/native-event-bridge.ts`. The id is sent as the
 * `"__CHANNEL__:<id>"` string Tauri's `Channel` arg deserializer expects.
 *
 * Wire protocol (tauri/src/ipc/channel.rs `channel_on`): Rust does NOT invoke
 * the callback with the event directly. Each `send` arrives as the envelope
 * `{ message: <event JSON>, index: N }` (deliveries may land out of order),
 * and channel close arrives as `{ end: true, index: N }`. The real
 * `GatewayEvent` lives at `envelope.message` — casting the envelope itself
 * as the event yields `type === undefined` for EVERY production event, which
 * is exactly how all live streams used to end in AI_EMPTY_RESPONSE while
 * stub-transport tests stayed green. `registerChannel` unwraps + reorders;
 * see `createChannelReceiver`.
 *
 * Off-shell every entry point returns `null` (same convention as
 * `invokeNative`), so the web build and unit tests never touch IPC.
 * For tests, inject a stub {@link GatewayTransport}.
 */
export type GatewayEvent =
	| { type: "text_delta"; delta: string }
	/** Live thinking from reasoning-first models; never part of the answer. */
	| { type: "reasoning"; delta: string }
	| {
			type: "tool_call_delta";
			index: number;
			id?: string | null;
			name?: string | null;
			arguments: string;
	  }
	| { type: "usage"; input_tokens: number; output_tokens: number }
	| {
			type: "error";
			message: string;
			/** Structured AgentError code (always set by Rust; defaults to AI_PROVIDER for old payloads). */
			code?: string | null;
			status?: number | null;
			retry_after_secs?: number | null;
	  }
	| { type: "done"; finish_reason: string }
	/**
	 * Unrecognized channel payload. Produced locally by `registerChannel`
	 * normalization when the IPC payload has no known `type` — the raw shape
	 * is captured as metadata ONLY (discriminator string + top-level keys,
	 * values never retained) so the next `AI_EMPTY_RESPONSE` names the
	 * dropped shape instead of reporting `undefined=N`. Never terminal,
	 * never progress.
	 */
	| { type: "unknown"; rawType: string; keys: string[] };
export interface GatewayChatBody {
	model: string;
	messages: unknown[];
	tools?: unknown;
	max_tokens?: number;
	temperature?: number;
	/** OpenAI-shaped tool_choice (P0-4 resume routing), forwarded verbatim. */
	tool_choice?: unknown;
	stream: boolean;
}
export interface GatewayLlmResponse {
	message: Record<string, unknown>;
	usage?: { input_tokens: number; output_tokens: number } | null;
	finish_reason?: string | null;
}
export interface GatewayConnectionTest {
	ok: boolean;
	category: string;
	message?: string | null;
	rate_limited: boolean;
	status?: number | null;
	retry_after_secs?: number | null;
}
/** Two-turn agent-path probe report (P0-B). Every step is independently set. */
export interface GatewayAgentProbeSteps {
	stream: boolean;
	tool_call: boolean;
	tool_exec: boolean;
	round_trip: boolean;
	final_text: boolean;
}
export interface GatewayAgentProbeReport {
	ok: boolean;
	steps: GatewayAgentProbeSteps;
	latency_ms: number;
	error_code: string | null;
	error_step:
		| "stream"
		| "tool_call"
		| "tool_exec"
		| "round_trip"
		| "final_text"
		| null;
	error_message?: string | null;
	status?: number | null;
	retry_after_secs?: number | null;
}
export interface GatewayStatus {
	connected: boolean;
	provider: string | null;
	model: string | null;
	persisted: boolean;
}
/** Injectable IPC surface: real Tauri internals in prod, stub in tests. */
export interface GatewayTransport {
	invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> | null;
	registerChannel(
		onEvent: (event: GatewayEvent) => void,
	): { id: number; dispose: () => void } | null;
}
export interface TauriInternals {
	invoke<T>(cmd: string, payload?: unknown): Promise<T>;
	transformCallback(callback: (data: unknown) => void, once?: boolean): number;
	unregisterCallback(id: number): void;
}
export function getInternals(): TauriInternals | null {
	if (typeof window === "undefined") return null;
	const internals = (
		window as unknown as { __TAURI_INTERNALS__?: Partial<TauriInternals> }
	).__TAURI_INTERNALS__;
	if (!internals) return null;
	if (typeof internals.invoke !== "function") return null;
	if (typeof internals.transformCallback !== "function") return null;
	if (typeof internals.unregisterCallback !== "function") return null;
	return internals as TauriInternals;
}
export const nativeTransport: GatewayTransport = {
	invoke<T>(
		command: string,
		args?: Record<string, unknown>,
	): Promise<T> | null {
		const internals = getInternals();
		if (!internals) return null;
		return internals.invoke<T>(command, args);
	},
	registerChannel(onEvent: (event: GatewayEvent) => void) {
		const internals = getInternals();
		if (!internals) return null;
		// Unwrap the Tauri Channel envelope (see module docstring) and
		// deliver inner events in index order. Raw callback payloads never
		// reach the consumer.
		const receiver = createChannelReceiver(onEvent);
		const id = internals.transformCallback((data: unknown) => {
			receiver.push(data);
		});
		let disposed = false;
		return {
			id,
			dispose: () => {
				if (disposed) return;
				disposed = true;
				internals.unregisterCallback(id);
			},
		};
	},
};
/**
 * Tauri v2 Channel receiver: unwraps `{message, index}` deliveries into
 * ordered `GatewayEvent`s and consumes the `{end, index}` close marker.
 *
 * Mirrors `@tauri-apps/api`'s `Channel` semantics without the dependency:
 * out-of-order deliveries are buffered by index and released in order; the
 * close marker flushes any buffered tail in index order. Non-envelope
 * payloads fall through to `normalizeGatewayEvent` (safety net — a future
 * delivery mode degrades to explicit `unknown`, never a silent drop).
 * Exported for unit tests.
 */
export function createChannelReceiver(emit: (event: GatewayEvent) => void): {
	push: (data: unknown) => void;
} {
	let nextIndex = 0;
	const pending = new Map<number, unknown>();
	let ended = false;
	const deliver = (payload: unknown) => emit(normalizeGatewayEvent(payload));
	const pump = () => {
		while (pending.has(nextIndex)) {
			const payload = pending.get(nextIndex);
			pending.delete(nextIndex);
			nextIndex += 1;
			deliver(payload);
		}
	};
	return {
		push: (data: unknown) => {
			if (!data || typeof data !== "object") return;
			const env = data as Record<string, unknown>;
			if (env.end === true) {
				ended = true;
				const rest = [...pending.entries()].sort((a, b) => a[0] - b[0]);
				pending.clear();
				for (const [, payload] of rest) deliver(payload);
				return;
			}
			if (!("message" in env)) {
				// Not a Channel envelope — normalize as-is so it stays visible.
				deliver(data);
				return;
			}
			if (ended) {
				// Post-close straggler: deliver immediately, ordering is moot.
				deliver(env.message);
				return;
			}
			const index =
				typeof env.index === "number" && Number.isInteger(env.index)
					? (env.index as number)
					: nextIndex;
			pending.set(index, env.message);
			pump();
		},
	};
}
/**
 * Normalize one event payload into a GatewayEvent.
 *
 * Known `type` discriminators pass through untouched. Anything else becomes
 * `{type:"unknown"}` carrying ONLY the discriminator string (or "missing")
 * and the top-level key names — values are never retained, so no content or
 * credential material can leak into diagnostics. Exported for unit tests.
 */
export function normalizeGatewayEvent(data: unknown): GatewayEvent {
	if (data !== null && typeof data === "object") {
		const record = data as Record<string, unknown>;
		const rawType = typeof record.type === "string" ? record.type : null;
		switch (rawType) {
			case "text_delta":
			case "reasoning":
			case "tool_call_delta":
			case "usage":
			case "done":
				return data as GatewayEvent;
			case "error": {
				// Structured AgentError contract: Rust always sets `code`
				// (e.g. AI_AUTH, AI_RATELIMIT, AI_MODEL...). Old payloads
				// without code/status still work — default to AI_PROVIDER.
				const message =
					typeof record.message === "string" && record.message.length > 0
						? record.message
						: "AI_PROVIDER: unknown gateway error";
				const code =
					typeof record.code === "string" && record.code.length > 0
						? record.code
						: "AI_PROVIDER";
				const status =
					typeof record.status === "number" && Number.isFinite(record.status)
						? record.status
						: record.status === null
							? null
							: undefined;
				const retryAfter =
					typeof record.retry_after_secs === "number" &&
					Number.isFinite(record.retry_after_secs) &&
					(record.retry_after_secs as number) >= 0
						? (record.retry_after_secs as number)
						: record.retry_after_secs === null
							? null
							: undefined;
				return {
					type: "error",
					message,
					code,
					...(status !== undefined ? { status } : {}),
					...(retryAfter !== undefined ? { retry_after_secs: retryAfter } : {}),
				};
			}
			default:
				break;
		}
		let keys: string[];
		try {
			keys = Object.keys(record).slice(0, 12);
		} catch {
			keys = [];
		}
		return { type: "unknown", rawType: rawType ?? "missing", keys };
	}
	return {
		type: "unknown",
		rawType: typeof data === "string" ? "string" : "missing",
		keys: [],
	};
}
export function randomStreamId(): string {
	if (typeof crypto !== "undefined" && "randomUUID" in crypto) {
		return crypto.randomUUID();
	}
	return `stream-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}
export function gatewayStatus(
	transport: GatewayTransport = nativeTransport,
): Promise<GatewayStatus> | null {
	return transport.invoke<GatewayStatus>("octavius_ai_status");
}
/**
 * Submit a credential to the vault. Write-only: the key travels one way
 * into Rust (session memory or OS store) and is never returned to JS.
 * Returns the vault status (connected / provider / model / persisted).
 */
export function gatewayConfigure(
	providerId: string,
	model: string,
	apiKey: string,
	persist: boolean,
	transport: GatewayTransport = nativeTransport,
): Promise<GatewayStatus> | null {
	return transport.invoke<GatewayStatus>("octavius_ai_configure", {
		providerId,
		model,
		apiKey,
		persist,
	});
}
/**
 * P0-C: activate an already-stored provider credential as the session
 * credential (provider switch without retyping the key). The vault is
 * authoritative: unknown providers or missing entries reject with
 * `AI_PROVIDER_CREDENTIAL_REQUIRED` and the caller must NOT update UI state.
 */
export function gatewayActivateProvider(
	providerId: string,
	model: string,
	transport: GatewayTransport = nativeTransport,
): Promise<GatewayStatus> | null {
	return transport.invoke<GatewayStatus>("octavius_ai_activate_provider", {
		providerId,
		model,
	});
}
/** Drop the session credential; `wipeVault` also removes the OS-stored entry. */
export function gatewayClear(
	wipeVault: boolean,
	transport: GatewayTransport = nativeTransport,
): Promise<boolean> | null {
	return transport.invoke<boolean>("octavius_ai_clear", { wipeVault });
}
export function gatewayGenerate(
	body: Omit<GatewayChatBody, "stream"> & {
		providerId: string;
		baseUrl?: string;
		headers?: Record<string, string>;
		runId?: string | null;
		requestId?: string;
		generation?: number | null;
	},
	transport: GatewayTransport = nativeTransport,
): Promise<GatewayLlmResponse> | null {
	const {
		providerId,
		baseUrl,
		headers,
		runId,
		requestId,
		generation,
		...rest
	} = body;
	return transport.invoke<GatewayLlmResponse>("octavius_ai_generate", {
		request: {
			provider_id: providerId,
			base_url: baseUrl ?? null,
			headers: headers ?? null,
			max_tokens: rest.max_tokens ?? null,
			temperature: rest.temperature ?? null,
			stream_id: null,
			run_id: runId ?? null,
			request_id: requestId ?? null,
			generation: generation ?? null,
			...rest,
		},
	});
}
export interface GatewayStreamHandle {
	streamId: string;
	/** Resolves when the Rust command settles (stream fully consumed). */
	done: Promise<string>;
	cancel: () => void;
}
/**
 * Open a gateway stream. The caller-supplied `streamId` is registered in Rust
 * *before* any bytes flow, so `cancel()` is valid from the first event.
 * The channel is always unregistered on terminal event, error, or cancel.
 */
// Grace budgets are module-level (not per-call) so conformance tests can
// shrink them. Production values below.
export let graceQuietMs = 2000;
export let graceMaxMs = 10_000;
/** Test-only grace override (ES module bindings are read-only to importers). */
export function __setGraceTimingsForTests(quietMs: number, maxMs: number) {
	graceQuietMs = quietMs;
	graceMaxMs = maxMs;
}
