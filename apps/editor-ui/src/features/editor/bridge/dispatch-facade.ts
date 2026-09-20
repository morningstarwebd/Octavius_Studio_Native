/**
 * bridge/dispatch-facade.ts
 *
 * THE one dispatch boundary (NATIVE_MIGRATION_PLAN_V2 Lock 1).
 *
 * RULE: the UI builds an editor intent exactly as today (via
 * `engine/commands.ts` factories) and calls ONE function. That function — and
 * nothing else in the UI — decides whether the intent executes on the Rust
 * store, the web TypeScript store, or both during migration.
 *
 * ```text
 * command (frozen { type, payload } from commands.ts)
 *   -> dispatchEditorCommand
 *        -> YES native shell: local TS dispatch (responsive UI, migration
 *           mirror) + invokeNative("octavius_dispatch") via the content router
 *        -> NO  native shell: local TS dispatch only (web product untouched)
 * ```
 *
 * WHY NOT `invokeNative` IN EVERY FACTORY: platform logic in 100+ factories
 * spreads the branch everywhere and blinds the wiring gate. The gate scans for
 * the `invoke("octavius_dispatch")` literal, which lives in exactly one place
 * (`native-content-driver.ts`) and is reused here — this file adds no new
 * command literal.
 *
 * ORDERING (additive contract, same as the driver it replaces at call sites):
 * the local dispatch runs FIRST and synchronously, so a broken shell can never
 * break the web editor. The native leg is awaited by the caller only when it
 * needs the outcome (e.g. hydrate afterwards); otherwise it is fire-and-forget
 * with failures reported, never swallowed (Lock 7: explicit degraded, never
 * silent).
 *
 * LOCK 2 FINAL STATE — RUST IS THE SOLE WRITER
 * --------------------------------------------
 * `bridge/native-authority.ts` decides whether the process is in `mirror`
 * mode (migration: the local TS dispatch is a real co-writer) or
 * `native-authority` mode (final: Rust owns state). Under native authority the
 * local leg still runs — the UI cannot await IPC per keystroke — but it runs
 * as a NON-UNDOABLE OPTIMISTIC PREVIEW: Rust history owns undo, so the local
 * stacks must not grow in parallel, and the Rust revision supersedes the local
 * projection at the next hydrate boundary. That is the whole of the change:
 * one branch here, not at 100+ call sites.
 */

import { isNativeShell } from "./native-event-bridge";
import { isNativeAuthority } from "./native-authority";
import {
	nativeContentRouter,
	type NativeContentRouter,
} from "./native-content-driver";
import type { EditorCommand } from "../engine/engine-core";
import { engineStore } from "../engine/engine-core";

/** Synchronous local dispatch (the TS EngineStore path). */
export type LocalDispatch = (
	command: EditorCommand,
	opts?: { skipHistory?: boolean },
) => void;

/** Extra knobs per dispatch; all optional. */
export interface FacadeDispatchOpts {
	skipHistory?: boolean;
	/** Receives native-leg failures. Defaults to console.error (never silent). */
	onNativeError?: (error: unknown) => void;
}

/** Injected seams so the facade is testable without Tauri or React. */
export interface FacadeDeps {
	isShell: () => boolean;
	/** Lock 2: true when Rust is the sole writer (local leg becomes preview-only). */
	isAuthority: () => boolean;
	router: Pick<NativeContentRouter, "dispatch">;
	reportError: (error: unknown) => void;
}

const defaultDeps: FacadeDeps = {
	isShell: isNativeShell,
	isAuthority: isNativeAuthority,
	router: nativeContentRouter,
	reportError: (error: unknown) => {
		console.error("[dispatch-facade] native dispatch failed", error);
	},
};

/**
 * Build the single dispatcher over a local store dispatch.
 *
 * The returned function applies the command locally first, then — only inside
 * the native shell — mirrors it to Rust and resolves with the native outcome:
 * `true` applied, `false` declined as no-op, `null` no shell / failed.
 *
 * Under native authority the local leg is a non-undoable optimistic preview
 * (see the module header): undo/redo live in Rust, so growing the TS history in
 * parallel would create a second undo authority.
 */
export function createEditorDispatcher(
	dispatchLocal: LocalDispatch,
	deps: FacadeDeps = defaultDeps,
): (
	command: EditorCommand,
	opts?: FacadeDispatchOpts,
) => Promise<boolean | null> {
	return (command, opts) => {
		// Lock 2: under native authority the local reducer result is a preview,
		// never a committed edit — so it contributes no history entry and Rust
		// remains the only undo authority. The force is TOTAL (not `??`): a call
		// site asking for `skipHistory: false` is not asking for a second undo
		// stack, it is asking this command to be undoable *somewhere* — and in
		// native mode that somewhere is Rust. In every other mode the caller's
		// explicit preference is honoured exactly as before.
		const localSkipHistory = deps.isAuthority() ? true : (opts?.skipHistory ?? false);
		dispatchLocal(command, { skipHistory: localSkipHistory });

		if (!deps.isShell()) return Promise.resolve(null);

		return deps.router.dispatch(command).catch((error: unknown) => {
			if (opts?.onNativeError) opts.onNativeError(error);
			else deps.reportError(error);
			return null;
		});
	};
}

/**
 * Module-level dispatcher for non-React modules (AI tools, scene drop
 * handlers) that cannot call the `useEngineDispatch` hook. Bound once to
 * the `engineStore` singleton — the same local-first + native-mirror
 * contract as the hook path, so these call sites collapse onto the facade
 * instead of hand-rolling `engineStore.dispatch` + `mirrorCommandToNative`.
 */
export const dispatchEditorCommand = createEditorDispatcher((command, opts) =>
	engineStore.dispatch(command, opts),
);
