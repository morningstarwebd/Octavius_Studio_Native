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
 * (`rust/engine/crates/octavius-core/src/commands.rs`). What was missing was the *caller*:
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
import { stage5Telemetry } from "./stage5-telemetry";
import { isNativeUiOnly } from "./native-command-scope";
import { isProjectSwitchInProgress } from "./project-switch";
import type { EditorCommand } from "../engine/engine-core";
import { isBlockedDuringPreview } from "../preview-mode";
import {
	CommandMailbox,
	type CommandMailboxStats,
	type CommandPriority,
} from "./command-mailbox";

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
	/**
	 * Open a native undo batch: dispatches until `batchEnd` collapse into ONE
	 * history entry (mirrors TS beginBatch). Resolves `null` off-shell.
	 */
	batchCommands?(commands: readonly EditorCommand[]): Promise<boolean | null>;
	batchBegin(): Promise<null>;
	/**
	 * Close a native undo batch. Safe without a matching begin (the Rust side
	 * guards depth 0). Resolves `null` off-shell.
	 */
	batchEnd(): Promise<null>;
	/**
	 * Abort a native undo batch. `restore=true` rolls the native project back
	 * to the pre-batch snapshot. Resolves `null` off-shell.
	 */
	batchCancel(restore: boolean): Promise<null>;
	/**
	 * Buffer clip ids in the native clipboard (Store-local, never history).
	 * Every TS `setClipboard` must pair with this so the buffers cannot
	 * diverge; the TS buffer stays as the synchronous local mirror.
	 * Resolves `null` off-shell.
	 */
	copyToClipboard(clipIds: string[]): Promise<boolean | null>;
	/**
	 * Native paste authority (plan V2 Phase 2 cutover): Rust performs the
	 * paste from its clipboard at the explicit `playheadMs` and mints the
	 * authoritative ids; the caller hydrates via `octavius_get_project` +
	 * local `LOAD_PROJECT` instead of constructing clips. Resolves `false`
	 * on decline (empty native clipboard — a no-op, not an error) and
	 * `null` off-shell (web keeps the local construction path).
	 */
	pasteFromClipboard(playheadMs: number): Promise<boolean | null>;
	/**
	 * Per-key keyframe mirrors (plan V2 Phase 5). Args are camelCase for the
	 * Rust snake_case params (clip_id→clipId, time_ms→timeMs,
	 * keyframe_id→keyframeId). Optional fields send explicit nulls so the
	 * wire shape is stable. Resolve `null` off-shell.
	 */
	keyframeAdd(args: {
		clipId: string;
		property: string;
		timeMs: number;
		value: unknown;
		interpolation?: string | null;
		keyframeId?: string | null;
	}): Promise<boolean | null>;
	keyframeUpdate(args: {
		clipId: string;
		property: string;
		keyframeId: string;
		value?: unknown;
		interpolation?: string | null;
	}): Promise<boolean | null>;
	keyframeRemove(args: { clipId: string; property: string; keyframeId: string }): Promise<
		boolean | null
	>;
	keyframeMove(args: {
		clipId: string;
		property: string;
		keyframeId: string;
		timeMs: number;
	}): Promise<boolean | null>;
	/**
	 * Per-mask mirrors. `effectId` selects the per-effect bag, null selects
	 * the clip bag (matches Rust Option<String>). Resolve `null` off-shell.
	 */
	maskAdd(args: { clipId: string; mask: unknown; effectId?: string | null }): Promise<
		boolean | null
	>;
	maskUpdate(args: {
		clipId: string;
		maskId: string;
		mask: unknown;
		effectId?: string | null;
	}): Promise<boolean | null>;
	maskRemove(args: { clipId: string; maskId: string; effectId?: string | null }): Promise<
		boolean | null
	>;
	getMailboxStats?: () => CommandMailboxStats;
	resetForProjectSwitch?: () => number;
	/**
	 * Run `operation` behind every command already enqueued on the shared
	 * mailbox (TL-D14 / B1). The discrete queue is strictly FIFO and a critical
	 * entry raises the barrier epoch (earlier interactive slots flush first),
	 * so when `operation` starts, every command dispatched before this call
	 * has settled (applied or rejected). Persistence (Save) must use this
	 * instead of `invokeNative` directly, or it can serialize a store that is
	 * still missing the newest edits.
	 *
	 * Rejects with `MailboxSaturatedError` when the critical queue is full;
	 * callers must surface that as a Save failure, never a silent success.
	 */
	enqueuePersistence<T>(operation: () => Promise<T> | null): Promise<T | null>;
}

function classifyEditorCommand(command: EditorCommand): {
	priority: CommandPriority;
	coalesceKey?: string;
	dependencyScope?: string;
} {
	const cmd = command as unknown as {
		type?: string;
		payload?: Record<string, unknown>;
	};
	const type = cmd.type ?? "";
	const payload = cmd.payload ?? {};
	const clipId =
		typeof payload.clipId === "string" && payload.clipId.length > 0
			? payload.clipId
			: undefined;
	switch (type) {
		case "UNDO":
		case "REDO":
		case "BEGIN_BATCH":
		case "END_BATCH":
		case "CANCEL_BATCH":
			return { priority: "critical" };
		case "SET_KEYFRAME_TRACK":
			return {
				priority: "interactive",
				coalesceKey: `SET_KEYFRAME_TRACK:${String(payload.clipId ?? "")}:${String(payload.property ?? "")}`,
				dependencyScope: clipId,
			};
		case "SET_KEYFRAME_TRACKS":
			return {
				priority: "interactive",
				coalesceKey: `SET_KEYFRAME_TRACKS:${String(payload.clipId ?? "")}`,
				dependencyScope: clipId,
			};
		case "UPDATE_CLIP_EFFECT":
		case "SET_EFFECT_PARAM":
			return {
				priority: "interactive",
				coalesceKey: `${type}:${String(payload.clipId ?? "")}:${String(payload.effectId ?? "")}:${String(payload.paramKey ?? payload.key ?? "")}`,
				dependencyScope: clipId,
			};
		case "SET_CLIP_OPACITY":
		case "SET_CLIP_TRANSFORM":
		case "SET_CLIP_VOLUME":
		case "SET_CLIP_PAN":
			return {
				priority: "interactive",
				coalesceKey: `${type}:${String(payload.clipId ?? "")}`,
				dependencyScope: clipId,
			};
		default:
			return { priority: "normal", dependencyScope: clipId };
	}
}

/**
 * Build the router over an injectable `invoke`.
 *
 * The command string is a **literal** on purpose: the bridge-wiring gate scans
 * source text for `invoke("<command>")`, so routing it through a constants map
 * would make the tripwire blind to this surface.
 */
/**
 * D16: the IPC payload is serialized when the mailbox drains, not when the
 * command is dispatched. The command object is captured by reference, so a
 * caller that mutates a payload after dispatching would change what Rust
 * receives while the local reducer already applied the original. Snapshot at
 * dispatch time. Commands are plain JSON data by contract; an exotic payload
 * that cannot be cloned keeps the old reference instead of failing the edit.
 */
function snapshotArgs<T extends Record<string, unknown>>(args: T): T {
	try {
		return structuredClone(args);
	} catch {
		return args;
	}
}

function snapshotCommand(command: EditorCommand): EditorCommand {
	try {
		return structuredClone(command) as EditorCommand;
	} catch {
		return command;
	}
}

export function createNativeContentRouter(nativeInvoke: NativeInvoke): NativeContentRouter {
	const mailbox = new CommandMailbox();
	const invoke = <T>(
		command: string,
		args?: Record<string, unknown>,
		options?: {
			priority?: CommandPriority;
			coalesceKey?: string;
			dependencyScope?: string;
			allowReservedCriticalSlot?: boolean;
		},
	) => {
		const enqueuedAt = performance.now();
		let startedAt = enqueuedAt;
		const record = (failed: boolean) => {
			const completedAt = performance.now();
			stage5Telemetry.recordCommandLatency({
				command,
				priority: String(options?.priority ?? "normal"),
				queued_ms: startedAt - enqueuedAt,
				execution_ms: completedAt - startedAt,
				total_ms: completedAt - enqueuedAt,
				at_ms: completedAt,
			});
			if (failed) return;
		};
		return mailbox.enqueue<T>(() => {
			startedAt = performance.now();
			const pending = nativeInvoke<T>(command, args) ?? null;
			if (pending && typeof pending.then === "function") {
				return pending.then(
					(value) => {
						record(false);
						return value;
					},
					(error: unknown) => {
						record(true);
						throw error;
					},
				);
			}
			record(false);
			return pending;
		}, options);
	};

	return {
		dispatch: (command) => {
			if (isNativeUiOnly(command)) return Promise.resolve(null);
			if (isBlockedDuringPreview(command.type)) return Promise.resolve(false);
			// Project-switch barrier (TL-D14 / B7.2): the store is being
			// replaced; a command built against the outgoing project must not
			// mutate the incoming one. Direct router callers (gesture code)
			// bypass the facade, so the refusal lives here too. `null` = no
			// native leg, the honest signal for a command that was not sent.
			if (isProjectSwitchInProgress()) return Promise.resolve(null);
			const classification = classifyEditorCommand(command);
			const pending = invoke<boolean>(
				"octavius_dispatch",
				snapshotArgs({
					command: command as unknown as Record<string, unknown>,
				}),
				classification,
			);
			return pending ?? Promise.resolve(null);
		},
		// Each command string below is a literal directly inside its invoke
		// call on purpose: verify/bridge-wiring-gate.mjs scans source text for
		// invoke("<command>"), and routing through a helper would blind it.
		batchCommands: (commands) => {
			const routable = commands
				.filter((command) => !isNativeUiOnly(command) && !isBlockedDuringPreview(command.type))
				.map(snapshotCommand);
			if (routable.length === 0) return Promise.resolve(null);
			return mailbox.enqueue(
				async () => {
					const begin = nativeInvoke<null>("octavius_batch_begin");
					if (begin === null) return null;
					await begin;
					let last: boolean | null = null;
					try {
						for (const command of routable) {
							const pending = nativeInvoke<boolean>("octavius_dispatch", {
								command: command as unknown as Record<string, unknown>,
							});
							if (pending === null) return null;
							last = await pending;
							if (last === false) {
								throw new Error(`native declined ${(command as { type?: unknown }).type ?? "command"} (reducer returned false)`);
							}
						}
						const end = nativeInvoke<null>("octavius_batch_end");
						if (end !== null) await end;
						return last;
					} catch (error) {
						const cancel = nativeInvoke<null>("octavius_batch_cancel", { restore: true });
						if (cancel !== null) await cancel;
						throw error;
					}
				},
				{ priority: "critical" },
			);
		},
		batchBegin: () => {
			const pending = invoke<null>("octavius_batch_begin", undefined, {
				priority: "critical",
			});
			return pending ?? Promise.resolve(null);
		},
		batchEnd: () => {
			const pending = invoke<null>("octavius_batch_end", undefined, {
				priority: "critical",
				allowReservedCriticalSlot: true,
			});
			return pending ?? Promise.resolve(null);
		},
		batchCancel: (restore) => {
			const pending = invoke<null>(
				"octavius_batch_cancel",
				{ restore },
				{ priority: "critical", allowReservedCriticalSlot: true },
			);
			return pending ?? Promise.resolve(null);
		},
		copyToClipboard: (clipIds) => {
			const pending = invoke<boolean>("octavius_clipboard_copy", { clipIds });
			return pending ?? Promise.resolve(null);
		},
		pasteFromClipboard: (playheadMs) => {
			const pending = invoke<boolean>("octavius_clipboard_paste", { playheadMs });
			return pending ?? Promise.resolve(null);
		},
		keyframeAdd: (args) => {
			const pending = invoke<boolean>("octavius_keyframe_add", {
				clipId: args.clipId,
				property: args.property,
				timeMs: args.timeMs,
				value: args.value as Record<string, unknown>,
				interpolation: args.interpolation ?? null,
				keyframeId: args.keyframeId ?? null,
			});
			return pending ?? Promise.resolve(null);
		},
		keyframeUpdate: (args) => {
			const pending = invoke<boolean>("octavius_keyframe_update", {
				clipId: args.clipId,
				property: args.property,
				keyframeId: args.keyframeId,
				value: (args.value ?? null) as Record<string, unknown>,
				interpolation: args.interpolation ?? null,
			});
			return pending ?? Promise.resolve(null);
		},
		keyframeRemove: (args) => {
			const pending = invoke<boolean>("octavius_keyframe_remove", {
				clipId: args.clipId,
				property: args.property,
				keyframeId: args.keyframeId,
			});
			return pending ?? Promise.resolve(null);
		},
		keyframeMove: (args) => {
			const pending = invoke<boolean>(
				"octavius_keyframe_move",
				{
					clipId: args.clipId,
					property: args.property,
					keyframeId: args.keyframeId,
					timeMs: args.timeMs,
				},
				{
					priority: "interactive",
					coalesceKey: `keyframeMove:${args.clipId}:${args.property}:${args.keyframeId}`,
					dependencyScope: args.clipId,
				},
			);
			return pending ?? Promise.resolve(null);
		},
		maskAdd: (args) => {
			const pending = invoke<boolean>("octavius_mask_add", {
				clipId: args.clipId,
				mask: args.mask as Record<string, unknown>,
				effectId: args.effectId ?? null,
			});
			return pending ?? Promise.resolve(null);
		},
		maskUpdate: (args) => {
			const pending = invoke<boolean>(
				"octavius_mask_update",
				{
					clipId: args.clipId,
					maskId: args.maskId,
					mask: args.mask as Record<string, unknown>,
					effectId: args.effectId ?? null,
				},
				{
					priority: "interactive",
					coalesceKey: `maskUpdate:${args.clipId}:${args.effectId ?? ""}:${args.maskId}`,
					dependencyScope: args.clipId,
				},
			);
			return pending ?? Promise.resolve(null);
		},
		maskRemove: (args) => {
			const pending = invoke<boolean>("octavius_mask_remove", {
				clipId: args.clipId,
				maskId: args.maskId,
				effectId: args.effectId ?? null,
			});
			return pending ?? Promise.resolve(null);
		},
		getMailboxStats: () => mailbox.getStats(),
		resetForProjectSwitch: () => mailbox.advanceContextEpoch(),
		enqueuePersistence: (operation) =>
			mailbox.enqueue(operation, { priority: "critical" }),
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
