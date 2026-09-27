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
	const channel = transport.registerChannel((event) => {
		// Record the terminal flag BEFORE handing the event to the consumer.
		// The consumer's handler can throw — e.g. `finish()` enqueueing onto a
		// controller the SDK already closed — and that exception escaped this
		// wrapper before the flag was set, so the backstop then reported
		// "stream ended without a final event" even though `done` had just
		// arrived. That masked every real outcome, including provider 429s.
		const isTerminal = event.type === "done" || event.type === "error";
		if (isTerminal) sawTerminal = true;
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
	// Backstop for a terminal event that never arrives (lost race, crashed
	// provider task). Keeps the consumer from hanging until the hard cap.
	let graceTimer: ReturnType<typeof setTimeout> | null = null;
	const armGraceTimer = () => {
		graceTimer = setTimeout(() => {
			graceTimer = null;
			if (settled || sawTerminal || cancelled) return;
			settle();
			onEvent({
				type: "error",
				message:
					"AI_STREAM_TRUNCATED: the provider stream ended without a final event.",
			});
		}, 5000);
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
