/**
 * bridge/native-content-driver.ts
 *
 * THE content-mutation surface (Fix 1 + Fix 4-D1, ledger §10.5 / I.1 / I.10.2).
 *
 * THE PROBLEM THIS SOLVES
 * -----------------------
 * `octavius_dispatch` (`apps/desktop/src-tauri/src/lib.rs`) has existed since
 * plan Step 4 and is documented as the desktop path's authoritative mutation
 * channel:
 *
 *   "React sends the SAME action objects it would dispatch to its own store;
 *    the native store is the authoritative editor state for the desktop path."
 *
 * The native reducer behind it is healthy — 97 `EditorCommand` variants
 * (`crates/octavius-core/src/commands.rs`). What was missing was the *caller*:
 * `verify/bridge-wiring-allowlist.json` listed ten read-only/transport
 * surfaces and no content-mutation entry, so every edit the user made reached
 * the TS store and stopped there. The native store then diverged, which is
 * exactly why a transition could be applied in the UI and never rendered by
 * the native pipeline, and why a media drop created TS tracks the native
 * timeline had never heard of.
 *
 * This module is that caller. It routes an already-built `EditorCommand` (the
 * exact object the TS reducer consumed) to the native store, and nothing else.
 *
 * WHAT IT DOES NOT DO
 * -------------------
 * It does NOT build commands, resolve payloads, or validate anything. The
 * command is built once, by `engine/commands.ts`, and the same frozen object
 * goes to both stores — so the two reducers cannot disagree about the request.
 * It also does NOT read state back: hydration is `octavius_get_project`'s job,
 * performed by the caller at a gesture boundary.
 *
 * ADDITIVE, NEVER REPLACING
 * -------------------------
 * Every call site keeps its existing `engineDispatch(...)`. The native call is
 * an additional write, so disabling the native shell (or the gate) leaves the
 * web editor exactly as it was — the same rule the transport driver follows.
 *
 * ARGUMENT NAMING
 * ---------------
 * Tauri 2 renames command arguments to **camelCase** by default, so the Rust
 * parameter `command: serde_json::Value` is sent as `{ command }`. The Rust
 * side deserializes it through `#[serde(rename = "…")]` on the command enum, so
 * the wire payload is the `{ type, payload }` object verbatim — no wrapper.
 */

import { invokeNative } from "./native-event-bridge";
import type { EditorCommand } from "../engine/engine-core";

/** The injectable IPC entry point, so the router is testable without Tauri. */
export type NativeInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

/**
 * Routes content mutations to the native store.
 *
 * Resolves to `null` when not running in the native shell, which is the
 * caller's signal to leave the web-only path in charge.
 */
export interface NativeContentRouter {
	/**
	 * Send one editor command to the native store.
	 *
	 * Resolves to `true` when the native reducer applied it, `false` when the
	 * reducer rejected it as a no-op (e.g. removing a transition that does not
	 * exist), and `null` when there is no native shell.
	 */
	dispatch(command: EditorCommand): Promise<boolean | null>;
}

/**
 * Build the router over an injectable `invoke`.
 *
 * The command string is a **literal** on purpose: the bridge-wiring gate scans
 * source text for `invoke("<command>")`, so routing it through a constants map
 * would make the tripwire blind to this surface.
 */
export function createNativeContentRouter(invoke: NativeInvoke): NativeContentRouter {
	return {
		dispatch: (command) => {
			const pending = invoke<boolean>("octavius_dispatch", {
				command: command as unknown as Record<string, unknown>,
			});
			return pending ?? Promise.resolve(null);
		},
	};
}

/** The router bound to the real IPC entry point. */
export const nativeContentRouter: NativeContentRouter =
	createNativeContentRouter(invokeNative);

/**
 * Fire-and-forget mirror of one editor command into the native store.
 *
 * Returns the pending promise so a caller that NEEDS to hydrate afterwards can
 * await it, but nothing is required to. Rejections are reported through
 * `onError` rather than swallowed: I.3 forbids pretending a native write
 * succeeded, and a silent failure here is precisely the divergence this module
 * exists to remove.
 *
 * Callers must pass the SAME object they gave their own reducer. Passing a
 * second, separately-built command would reintroduce the divergence.
 */
export function mirrorCommandToNative(
	command: EditorCommand,
	onError?: (error: unknown) => void,
): Promise<boolean | null> | null {
	const pending = nativeContentRouter.dispatch(command);
	if (!pending) return null;
	return pending.catch((error) => {
		if (onError) onError(error);
		else {
			// No handler supplied: surface it, do not hide it.
			console.error("[native-content-driver] native dispatch failed", error);
		}
		return null;
	});
}
