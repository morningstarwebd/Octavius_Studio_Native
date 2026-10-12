/**
 * bridge/native-gesture-batch.ts
 *
 * One slider drag = one undoable intent, on BOTH stacks.
 *
 * A brightness drag emits dozens of UPDATE_CLIPs (RAF-throttled, ~60/s).
 * Without a gesture batch each one costs its own undo entry — locally
 * (`EngineStore` pushes per dispatch outside a batch) and natively (every
 * `octavius_dispatch` outside `octavius_batch_begin/end` is its own history
 * entry). Undoing a drag would then take dozens of presses and interleave
 * with the preview refreshes the same ticks schedule.
 *
 * The batch wraps the gesture: `begin()` on pointer-down, `end()` on commit.
 * Both legs are safe no-ops when unbalanced (`EngineStore.endBatch` guards
 * depth 0 and pushes nothing when state is unchanged; Rust `end_batch`
 * likewise publishes nothing for an empty batch), so a missed commit cannot
 * corrupt history — at worst the next gesture joins the stale batch, which
 * the panel's unmount cleanup bounds.
 *
 * Nesting is safe on both sides (`beginBatch`/`Store::begin_batch` nest), so
 * a slider moving inside an outer batch (timeline drag, AI task) simply joins
 * it instead of closing it early.
 */

import { isNativeShell } from "./native-event-bridge";
import { engineStore } from "../engine/engine-core";
import { nativeContentRouter } from "./native-content-driver";

/** Injectable seams so the batch is testable without a store or Tauri. */
export interface GestureBatchDeps {
	/** Whether the native leg applies (web build: local only). */
	isShell: () => boolean;
	beginLocal: (before?: unknown) => void;
	endLocal: (description?: string) => void;
	cancelLocal: () => void;
	beginNative: () => Promise<unknown>;
	endNative: () => Promise<unknown>;
	cancelNative: () => Promise<unknown>;
}

const defaultDeps: GestureBatchDeps = {
	isShell: isNativeShell,
	beginLocal: () => engineStore.beginBatch(),
	endLocal: (description?: string) => engineStore.endBatch(description),
	cancelLocal: () => engineStore.cancelBatch(),
	beginNative: () => nativeContentRouter.batchBegin(),
	endNative: () => nativeContentRouter.batchEnd(),
	cancelNative: () => nativeContentRouter.batchCancel(false),
};

export interface GestureBatch {
	/** Open the gesture batch (idempotent — a second begin joins, never nests). */
	begin: () => void;
	/** Close and record the gesture as ONE undo entry (no-op when closed). */
	end: (description?: string) => void;
	/** Abandon the bookkeeping, keeping applied values (no-op when closed). */
	cancel: () => void;
	/** True between `begin` and `end`/`cancel` (diagnostics and tests). */
	isOpen: () => boolean;
}

/**
 * Build a gesture batch over injected begin/end primitives. The production
 * singleton below binds the real engine store + native router.
 */
export function createGestureBatch(
	deps: GestureBatchDeps = defaultDeps,
): GestureBatch {
	let open = false;
	const fireNative = (call: () => Promise<unknown>): void => {
		if (!deps.isShell()) return;
		void call().catch(() => {
			// Batching is bookkeeping, not content: a failed begin/end must
			// never break the gesture's edits (Lock 7: the dispatches already
			// reported any failure of their own).
		});
	};
	return {
		begin: () => {
			if (open) return;
			open = true;
			deps.beginLocal();
			fireNative(deps.beginNative);
		},
		end: (description?: string) => {
			if (!open) return;
			open = false;
			deps.endLocal(description);
			fireNative(deps.endNative);
		},
		cancel: () => {
			if (!open) return;
			open = false;
			deps.cancelLocal();
			fireNative(deps.cancelNative);
		},
		isOpen: () => open,
	};
}

/**
 * The production edit-gesture batch: one drag across any effect/panel slider
 * costs one local AND one native undo entry. Panels `begin()` on gesture
 * start (slider pointer-down) and `end(label)` on commit, and close it in
 * their unmount cleanup so a torn-down gesture cannot leak an open batch.
 */
export const editGestureBatch: GestureBatch = createGestureBatch();
