/**
 * hooks/use-preview-render-status.ts
 *
 * The UI side of the unified preview-render pipeline (green bar contract).
 *
 * WHAT THIS OWNS
 * --------------
 * - the single `octavius://preview-render-status` subscription (the backend
 *   coalesces to ~8 Hz; terminal states arrive ≈30 Hz — no client timer);
 * - one initial `octavius_preview_render_status` pull so the first paint
 *   shows truth before the first emission;
 * - the action surface (enable / Render In-to-Out / cancel / clear / tier)
 *   over `native-preview-render-client.ts`, with every rejection RECORDED
 *   on the state, never swallowed (I.3: never fake success);
 * - the `preview-render-in-to-out` window event (fired by the menu bar and
 *   the Enter shortcut) → the same generate call, with optional
 *   `{ fromMs, toMs }` detail.
 *
 * Off-shell (web build) the subscription resolves null and the first pull
 * resolves null: the hook is inert and the bar renders nothing.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import {
	defaultNativePreviewRenderClient,
	NATIVE_PREVIEW_RENDER_STATUS_EVENT,
	type NativePreviewRenderStatus,
	type NativePreviewRenderTier,
} from "../bridge/native-preview-render-client";
import { listenNativeEvent, type UnlistenFn } from "../bridge/native-event-bridge";
import { useEngineSelector } from "../engine/engine-provider";

/** The window CustomEvent the menu bar / Enter shortcut dispatch. */
export const PREVIEW_RENDER_IN_TO_OUT_EVENT = "preview-render-in-to-out";

/** The window CustomEvent the menu bar's Cancel item dispatches. */
export const PREVIEW_RENDER_CANCEL_EVENT = "preview-render-cancel";

export interface UsePreviewRenderStatus {
	/** Latest status table; null off-shell or before the first pull. */
	status: NativePreviewRenderStatus | null;
	/** The most recent failure, surfaced (never a silent no-op). */
	lastError: string | null;
	setEnabled(enabled: boolean): void;
	/**
	 * "Render In-to-Out" over the mark range (or the full sequence when the
	 * marks are absent). `tier` applies to THIS job; a tier select in the
	 * panel is component state, never a render trigger.
	 */
	requestInToOut(fromMs?: number, toMs?: number, tier?: NativePreviewRenderTier): void;
	cancelAll(): void;
	clear(): void;
}

export function usePreviewRenderStatus(): UsePreviewRenderStatus {
	const clientRef = useRef<ReturnType<
		typeof defaultNativePreviewRenderClient
	> | null>(null);
	if (clientRef.current === null) {
		clientRef.current = defaultNativePreviewRenderClient();
	}
	const client = clientRef.current;
	const [status, setStatus] = useState<NativePreviewRenderStatus | null>(null);
	const [lastError, setLastError] = useState<string | null>(null);

	// The marks, read for the in-to-out fallback below. The menu-bar item
	// dispatches its event WITHOUT a range (it cannot read the engine
	// store), so "Render Previews In-to-Out" must honor the marks HERE.
	// A ref keeps the event-handler identity stable — mark changes must
	// not re-subscribe the window listener.
	const markIn = useEngineSelector((s) => s.ui?.markIn ?? null);
	const markOut = useEngineSelector((s) => s.ui?.markOut ?? null);
	const marksRef = useRef<{ markIn: number | null; markOut: number | null }>({
		markIn: null,
		markOut: null,
	});
	marksRef.current = { markIn, markOut };
	const failure = useCallback((error: unknown) => {
		const message = error instanceof Error ? error.message : String(error);
		setLastError(`${message}`);
	}, []);

	// THE subscription + first-pull. Handler identity is stable; the stream
	// REPLACES the whole table each emission (the Rust side publishes the
	// full table), so state is one object, not accumulations.
	useEffect(() => {
		let disposed = false;
		const unlisten: UnlistenFn | null = listenNativeEvent<
			NativePreviewRenderStatus
		>(
			NATIVE_PREVIEW_RENDER_STATUS_EVENT,
			(payload) => {
				if (disposed) return;
				setStatus(payload);
				setLastError(null);
			},
			// A failed listener receives no events ever — surface it (I.3).
			{ onError: (error: unknown) => failure(error) },
		);
		void client.status().then(
			(initial) => {
				if (!disposed && initial) setStatus(initial);
			},
			failure,
		);
		return () => {
			disposed = true;
			unlisten?.();
		};
	}, [client, failure]);

	// The menu bar / keyboard entry point funnels through the same action.
	useEffect(() => {
		const handler = (e: Event) => {
			const detail = (e as CustomEvent).detail as
				| { fromMs?: number; toMs?: number; tier?: NativePreviewRenderTier }
				| undefined;
			// Range: the event detail when present (panel button, Enter
			// shortcut), else the marks this hook can see (menu-bar item).
			const { markIn, markOut } = marksRef.current;
			const fromMs =
				detail?.fromMs !== undefined
					? detail.fromMs
					: markIn != null && markOut != null
					? Math.min(markIn, markOut)
					: markIn != null
					? markIn
					: undefined;
			const toMs =
				detail?.toMs !== undefined
					? detail.toMs
					: markIn != null && markOut != null
					? Math.max(markIn, markOut)
					: markOut != null
					? markOut
					: undefined;
			void client
				.setEnabled(true)
				.then(() => client.generate(fromMs, toMs, detail?.tier))
				.then(() => setLastError(null), failure);
		};
		window.addEventListener(PREVIEW_RENDER_IN_TO_OUT_EVENT, handler);
		return () =>
			window.removeEventListener(PREVIEW_RENDER_IN_TO_OUT_EVENT, handler);
	}, [client, failure]);

	// The menu bar's Cancel Preview Render item.
	useEffect(() => {
		const handler = () => {
			void client.cancel().then(() => setLastError(null), failure);
		};
		window.addEventListener(PREVIEW_RENDER_CANCEL_EVENT, handler);
		return () =>
			window.removeEventListener(PREVIEW_RENDER_CANCEL_EVENT, handler);
	}, [client, failure]);

	const setEnabled = useCallback(
		(enabled: boolean) => {
			void client.setEnabled(enabled).then(() => setLastError(null), failure);
		},
		[client, failure],
	);
	const requestInToOut = useCallback(
		(fromMs?: number, toMs?: number, tier?: NativePreviewRenderTier) => {
			void client
				.setEnabled(true)
				.then(() => client.generate(fromMs, toMs, tier))
				.then(() => setLastError(null), failure);
		},
		[client, failure],
	);
	const cancelAll = useCallback(() => {
		void client.cancel().then(() => setLastError(null), failure);
	}, [client, failure]);
	const clear = useCallback(() => {
		void client.clear().then(() => setLastError(null), failure);
	}, [client, failure]);

	return { status, lastError, setEnabled, requestInToOut, cancelAll, clear };
}
