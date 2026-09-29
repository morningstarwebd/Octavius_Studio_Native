/**
 * bridge/native-event-bridge.ts
 *
 * Zero-dependency Tauri 2 event adapter (GATE 1.2, ledger I.6 / I.10.2).
 *
 * WHY THIS IS NOT `@tauri-apps/api`
 * ---------------------------------
 * The web editor is the frozen reference (I.6). Pulling `@tauri-apps/api` into
 * `apps/editor-ui` would add a dependency the web build does not need, and would
 * make the editor UI platform-aware in a way it currently is not. So this file
 * speaks the same wire protocol the package does, using only what Tauri already
 * injects into the page, and it is **inert outside the Tauri host**: when
 * `window.__TAURI_INTERNALS__` is absent every entry point degrades to `null` /
 * a no-op, so the browser build's behaviour and dependency graph are untouched.
 *
 * THE PROTOCOL (verified against tauri 2.11.5, not guessed)
 * --------------------------------------------------------
 * `tauri/scripts/core.js` injects `window.__TAURI_INTERNALS__` with:
 *   - `invoke(cmd, payload) -> Promise` — the IPC entry point
 *   - `transformCallback(cb, once?) -> u32` — registers a JS callback and
 *     returns the integer id Rust will call it by
 *   - `unregisterCallback(id)`
 *   - `runCallback(id, data)` — what actually invokes the JS callback
 *
 * `tauri/src/event/plugin.rs` registers the core `event` plugin commands
 * `listen` / `unlisten` / `emit` / `emit_to`, so the IPC command strings are
 * `plugin:event|listen` and `plugin:event|unlisten`.
 *
 * `listen(webview, event: EventName, target: EventTarget, handler: CallbackFn)`
 * — `EventTarget` is `#[serde(tag = "kind")]`, so `EventTarget::Any` serializes
 * as `{"kind":"Any"}`; `CallbackFn(pub u32)` is a bare integer.
 *
 * `tauri/src/event/mod.rs::event_initialization_script` defines
 * `window.__internal_unstable_listeners_function_id__(eventData, ids)`, which
 * sets `eventData.id` and calls `runCallback(listener.handlerId, eventData)`.
 * `emit_js_script` builds that `eventData` as `{ event, payload }`. So the
 * handler always receives the envelope `{ event, payload, id }` — **not** the
 * payload alone. That is why this adapter unwraps `.payload` for the caller.
 *
 * `tauri/src/event/listener.rs::emit_js_filter` only delivers to a JS listener
 * whose registered target satisfies `match_any_or_filter`; with no filter (the
 * `app.emit` path) only `EventTarget::Any` matches. So `{ kind: "Any" }` is the
 * correct and only target for a shell-wide emit.
 *
 * NO POLLING. Delivery is push-only: the shell's `eval` reaches our callback
 * directly. There is no timer, no interval, and no re-request in this file.
 */

/** The subset of Tauri's injected `window.__TAURI_INTERNALS__` used here. */
interface TauriInternals {
	invoke<T>(cmd: string, payload?: unknown): Promise<T>;
	transformCallback(callback: (data: unknown) => void, once?: boolean): number;
	unregisterCallback(id: number): void;
}

/**
 * Read the injected internals object, or `null` when not running in the native
 * shell. Every capability is checked individually rather than trusting the
 * object's presence: a partial/stale injection must degrade to "no native
 * shell" instead of throwing somewhere deep in a playback callback.
 */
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

/**
 * True only inside the native shell. Callers use this to decide whether to
 * install a native surface at all; the surfaces themselves are already safe to
 * call when it is false.
 */
export function isNativeShell(): boolean {
	return getInternals() !== null;
}

/**
 * The envelope Tauri's event plugin hands to a registered handler.
 * See `event_initialization_script` + `emit_js_script` above.
 */
export interface NativeEventEnvelope<T> {
	/** The event name, e.g. `octavius://playback-tick`. */
	event: string;
	/** The deserialized Rust payload. */
	payload: T;
	/** The Rust-side event id assigned by `listen`. */
	id: number;
}

/** Unsubscribe handle. Safe to call more than once. */
export type UnlistenFn = () => void;

/**
 * Default bound for a native command round-trip.
 *
 * Tauri's own `core.js` logs "[TAURI] Couldn't find callback id ..." when the
 * frontend reloads while Rust is running an async operation: the JS callback
 * id is dead, so the `invoke()` promise NEVER settles — neither resolves nor
 * rejects. Without a bound, every bare `await invokeNative(...)` hangs
 * forever (busy spinner, no error bar, agent run stalled). The timeout turns
 * that silent hang into a rejection the existing catch paths already handle.
 */
export const DEFAULT_INVOKE_TIMEOUT_MS = 60_000;

/** Per-call options for {@link invokeNative}. */
export interface NativeInvokeOptions {
	/**
	 * Bound for this command in milliseconds. Defaults to
	 * {@link DEFAULT_INVOKE_TIMEOUT_MS}. Non-positive disables the bound
	 * (for commands that legitimately outlive it — prefer events for those).
	 */
	timeoutMs?: number;
}

/**
 * Invoke a native command.
 *
 * Returns `null` when not running in the native shell, so callers can no-op
 * instead of branching on the platform themselves. The promise rejects if the
 * Rust side returns an error — callers must decide whether that is fatal or
 * recoverable (I.3: never silently pretend it succeeded).
 *
 * The promise ALSO rejects on timeout, so a callback dropped by a reload can
 * never wedge the caller forever.
 */
export function invokeNative<T>(
	command: string,
	args?: Record<string, unknown>,
	options: NativeInvokeOptions = {},
): Promise<T> | null {
	const internals = getInternals();
	if (!internals) return null;
	const timeoutMs = options.timeoutMs ?? DEFAULT_INVOKE_TIMEOUT_MS;
	const pending = internals.invoke<T>(command, args);
	if (!(timeoutMs > 0)) return pending;
	let timer: ReturnType<typeof setTimeout> | undefined;
	const bound = new Promise<T>((_, reject) => {
		timer = setTimeout(() => {
			reject(
				new Error(
					`Native command "${command}" timed out after ${timeoutMs}ms ` +
						`(the shell may have reloaded mid-call).`,
				),
			);
		}, timeoutMs);
	});
	return Promise.race([pending, bound]).finally(() => {
		if (timer !== undefined) clearTimeout(timer);
	});
}

/**
 * Cold-start readiness ping (startup watchdog fix).
 *
 * Fire-and-forget `octavius_ping` proving WebView → IPC is alive end to end.
 * The shell marks its `ipc-ready` startup stage and disarms the watchdog;
 * without a ping from a live WebView the watchdog correctly keeps reporting.
 *
 * Off-shell this is a silent no-op (`invokeNative` returns `null`). A
 * rejected ping is logged, never an unhandled rejection (Lock 7: failures
 * are reported, not swallowed and not thrown into boot).
 */
export function reportBootReady(): void {
	invokeNative<string>("octavius_ping")?.then(
		(body) => {
			console.log(`[native] boot ping ok (${body})`);
		},
		(error: unknown) => {
			console.error("[native] boot ping failed", error);
		},
	);
}

/** Lifecycle callbacks for a native event subscription. */
export interface NativeEventSubscription {
	/** Called after Rust acknowledges the listener. */
	onReady?: (eventId: number) => void;
	/** Called if Rust rejects the listener. A failed listener receives no events. */
	onError?: (error: unknown) => void;
}

/**
 * Subscribe to a native event emitted by the Rust shell.
 *
 * Returns `null` when not running in the native shell — callers treat that as
 * "this surface does not exist here" rather than an error, which is what keeps
 * the web build a no-op.
 *
 * The returned function is idempotent and unsubscribes on both sides: it calls
 * `plugin:event|unlisten` so Rust stops emitting to us, and unregisters the JS
 * callback so the id cannot be reused after teardown.
 */
export function listenNativeEvent<T>(
	event: string,
	handler: (payload: T, envelope: NativeEventEnvelope<T>) => void,
	subscription: NativeEventSubscription = {},
): UnlistenFn | null {
	const internals = getInternals();
	if (!internals) return null;

	const callbackId = internals.transformCallback((data: unknown) => {
		const envelope = data as NativeEventEnvelope<T> | null | undefined;
		if (!envelope || typeof envelope !== "object") return;
		handler(envelope.payload, envelope);
	});

	let eventId: number | null = null;
	let disposed = false;

	// Tear down the Rust-side listener, then the JS callback. `unregisterCallback`
	// is a Map delete, so a double call is harmless.
	const release = (id: number) => {
		void internals
			.invoke("plugin:event|unlisten", { event, eventId: id })
			.catch(() => {
				// Best effort: the webview may already be gone (reload/close).
			})
			.finally(() => internals.unregisterCallback(callbackId));
	};

	void internals
		.invoke<number>("plugin:event|listen", {
			event,
			target: { kind: "Any" },
			handler: callbackId,
		})
		.then((id) => {
			// `disposed` can be set while this promise is in flight (React StrictMode
			// double-mounts effects, and a fast unmount is normal). If so, finish the
			// teardown here rather than leaking a Rust-side listener.
			if (disposed) release(id);
			else {
				eventId = id;
				subscription.onReady?.(id);
			}
		})
		.catch((error: unknown) => {
			// The listen call itself failed — drop the callback so the id is not
			// retained for an event that will never be delivered. Report the
			// failure rather than leaving the caller believing it is subscribed.
			internals.unregisterCallback(callbackId);
			subscription.onError?.(error);
		});

	return () => {
		if (disposed) return;
		disposed = true;
		// If `listen` has not resolved yet, the `.then` above performs the release.
		if (eventId !== null) release(eventId);
	};
}
