/**
 * gateway-client.ts — typed Tauri IPC for the Rust AI Gateway.
 *
 * Zero-dependency (no `@tauri-apps/api`): streaming rides a Channel-compatible
 * callback id registered through the same `window.__TAURI_INTERNALS__` surface
 * documented in `bridge/native-event-bridge.ts`. The id is sent as the
 * `"__CHANNEL__:<id>"` string Tauri's `Channel` arg deserializer expects,
 * and Rust invokes it once per event.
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
	| { type: "error"; message: string }
	| { type: "done"; finish_reason: string };

export interface GatewayChatBody {
	model: string;
	messages: unknown[];
	tools?: unknown;
	max_tokens?: number;
	temperature?: number;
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

interface TauriInternals {
	invoke<T>(cmd: string, payload?: unknown): Promise<T>;
	transformCallback(callback: (data: unknown) => void, once?: boolean): number;
	unregisterCallback(id: number): void;
}

function getInternals(): TauriInternals | null {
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
		// Rust `Channel<T>` calls this id once per serialized event. Unlike
		// the event-plugin envelope, the payload arrives unwrapped.
		const id = internals.transformCallback((data: unknown) => {
			onEvent(data as GatewayEvent);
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
	},
	transport: GatewayTransport = nativeTransport,
): Promise<GatewayLlmResponse> | null {
	const { providerId, baseUrl, headers, ...rest } = body;
	return transport.invoke<GatewayLlmResponse>("octavius_ai_generate", {
		request: {
			provider_id: providerId,
			base_url: baseUrl ?? null,
			headers: headers ?? null,
			max_tokens: rest.max_tokens ?? null,
			temperature: rest.temperature ?? null,
			stream_id: null,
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

export function gatewayStream(
	body: Omit<GatewayChatBody, "stream"> & {
		providerId: string;
		baseUrl?: string;
		headers?: Record<string, string>;
		streamId?: string;
	},
	onEvent: (event: GatewayEvent) => void,
	transport: GatewayTransport = nativeTransport,
): GatewayStreamHandle | null {
	// Terminal events own the channel's lifetime. The Rust command returns
	// `Ok(stream_id)` as soon as its loop ends, and that invoke response can
	// arrive BEFORE the channel events it already emitted (they travel as
	// separate IPC messages). Disposing on invoke resolution therefore used to
	// unregister the callback and DROP the final `error`/`done` — the consumer
	// never settled and only the hard timeout ever reported anything. That is
	// how a real provider error surfaced to the user as "AI_PROVIDER_TIMEOUT".
	let settleRef: () => void = () => undefined;
	let sawTerminal = false;
	let settled = false;
	let cancelled = false;
	let seenEvents = 0;
	let lastEventAt = Date.now();
	const channel = transport.registerChannel((event) => {
		seenEvents += 1;
		lastEventAt = Date.now();
		// Record the terminal flag BEFORE handing the event to the consumer.
		// The consumer's handler can throw — e.g. `finish()` enqueueing onto a
		// controller the SDK already closed — and that exception escaped this
		// wrapper before the flag was set, so the backstop then reported
		// "stream ended without a final event" even though `done` had just
		// arrived. That masked every real outcome, including provider 429s.
		const isTerminal = event.type === "done" || event.type === "error";
		if (isTerminal) sawTerminal = true;
		if (typeof console !== "undefined") {
			// One line per stream, not per event: proves what actually reached
			// the callback when a run misbehaves.
			if (isTerminal) {
				console.log(
					`[ai] terminal event received: ${event.type} (events so far: ${seenEvents})`,
				);
			} else if (seenEvents === 1) {
				console.log(
					`[ai] first gateway event: ${event.type} (channel callback id ${channel?.id ?? -1})`,
				);
			}
		}
		try {
			onEvent(event);
		} catch {
			// A consumer-side failure must not corrupt our terminal bookkeeping.
		}
		if (isTerminal) settleRef();
	});
	if (!channel) return null;
	const streamId = body.streamId ?? randomStreamId();
	const settle = () => {
		if (settled) return;
		settled = true;
		if (graceTimer != null) clearTimeout(graceTimer);
		channel.dispose();
	};
	settleRef = settle;
	const { providerId, baseUrl, headers, streamId: _ignored, ...rest } = body;
	// Rust's `octavius_ai_stream` returns ONLY after its read loop has ended, so
	// the invoke resolution is AUTHORITATIVE: the provider is done. Any channel
	// event it emitted before returning is already queued for the webview, so a
	// short grace lets those land and then we close deterministically.
	//
	// The previous 5s "no terminal event => TRUNCATED" verdict was a guess, and
	// it was wrong often enough to overwrite real outcomes (every successful
	// answer, and every provider 429) with a fake error. Now: synthesize the
	// terminal event the provider effectively sent — but only once the channel
	// has gone QUIET. A fixed 400ms cutoff fired while late deltas were still
	// landing and reported AI_EMPTY_RESPONSE for answers that were merely slow
	// to cross the IPC bridge; re-arming while events arrive removes that race
	// while staying deterministic (absolute cap, no hangs).
	let graceTimer: ReturnType<typeof setTimeout> | null = null;
	const armGraceTimer = () => {
		const deadline = Date.now() + graceMaxMs;
		const tick = () => {
			graceTimer = null;
			if (settled || sawTerminal || cancelled) return;
			if (Date.now() - lastEventAt < graceQuietMs && Date.now() < deadline) {
				graceTimer = setTimeout(tick, graceQuietMs);
				return;
			}
			const received = seenEvents;
			settle();
			if (received === 0) {
				// Nothing at all arrived: a real failure, and worth saying so.
				onEvent({
					type: "error",
					message:
						"AI_EMPTY_STREAM: the provider returned no events at all. The free tier may be rejecting or queuing this model.",
				});
				return;
			}
			// Deltas arrived but the terminal event did not. The stream is over
			// (the command returned) and the channel is quiet, so finish it; a
			// genuinely empty answer is then reported by the model's own
			// empty-response guard, with the real content preserved.
			onEvent({ type: "done", finish_reason: "stop" });
		};
		graceTimer = setTimeout(tick, 400);
	};
	const done = (async (): Promise<string> => {
		try {
			await transport.invoke<string>("octavius_ai_stream", {
				request: {
					provider_id: providerId,
					base_url: baseUrl ?? null,
					headers: headers ?? null,
					max_tokens: rest.max_tokens ?? null,
					temperature: rest.temperature ?? null,
					stream_id: streamId,
					...rest,
				},
				// Tauri maps top-level args camelCase → snake_case (`onEvent` →
				// `on_event`), and `Channel<T>` deserializes from the string
				// `"__CHANNEL__:<id>"` (tauri/ipc/channel.rs `CommandArg` impl) —
				// a bare numeric id or snake_case key is rejected as invalid args.
				onEvent: `__CHANNEL__:${channel.id}`,
			});
			armGraceTimer();
			return streamId;
		} catch (error) {
			// An invoke rejection (invalid args, command missing) is terminal and
			// must close the stream; the caller's `.catch` reports it.
			settle();
			throw error;
		}
	})();
	return {
		streamId,
		done,
		cancel: () => {
			cancelled = true;
			settle();
			void transport
				.invoke<boolean>("octavius_ai_cancel", { streamId })
				?.catch(() => undefined);
		},
	};
}

export function gatewayDiscover(
	providerId: string,
	baseUrl?: string,
	transport: GatewayTransport = nativeTransport,
): Promise<string[]> | null {
	return transport.invoke<string[]>("octavius_ai_discover", {
		providerId,
		baseUrl: baseUrl ?? null,
	});
}

export function gatewayTest(
	providerId: string,
	model: string,
	baseUrl?: string,
	transport: GatewayTransport = nativeTransport,
): Promise<GatewayConnectionTest> | null {
	return transport.invoke<GatewayConnectionTest>("octavius_ai_test", {
		providerId,
		baseUrl: baseUrl ?? null,
		model,
	});
}

/**
 * P0-B: two-turn agent-path probe. Unlike `gatewayTest` (non-streaming,
 * no tools), this runs the REAL agent contract server-side: streaming +
 * tool-call emission + local side-effect-free ping execution + tool-result
 * round-trip + final text. The Rust command returns a per-step report; a
 * passing report proves the Agent X inference path, not just reachability.
 */
export function gatewayAgentProbe(
	providerId: string,
	model: string,
	baseUrl?: string,
	transport: GatewayTransport = nativeTransport,
): Promise<GatewayAgentProbeReport> | null {
	return transport.invoke<GatewayAgentProbeReport>(
		"octavius_ai_stream_probe",
		{
			providerId,
			baseUrl: baseUrl ?? null,
			model,
		},
	);
}
