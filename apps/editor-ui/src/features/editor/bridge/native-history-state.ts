/**
 * bridge/native-history-state.ts
 *
 * Cached native-history snapshot for the shell (plan V2 Phase 3 cutover).
 *
 * WHY A CACHE, NOT A POLL: the plan forbids per-frame polling — the native
 * clock already emits `octavius://project-changed` on every content
 * mutation, and `installNativeRevisionMirror` refreshes this snapshot from
 * that push path. Callers that just mutated (undo/redo/paste/open) refresh
 * explicitly after hydrating. The web build never touches this module
 * (every entry degrades to the TS store when there is no shell).
 */

import { isNativeShell } from "./native-event-bridge";
import {
	nativeHistoryClient,
	type NativeHistoryClient,
} from "./native-history-client";

/** What the shell's undo/redo buttons read. */
export interface NativeHistorySnapshot {
	canUndo: boolean;
	canRedo: boolean;
	revision: number;
}

type Listener = () => void;

const listeners = new Set<Listener>();

let snapshot: NativeHistorySnapshot = { canUndo: false, canRedo: false, revision: 0 };

function emit(): void {
	for (const listener of listeners) {
		try {
			listener();
		} catch (error) {
			console.error("[native-history-state] listener failed", error);
		}
	}
}

/** Subscribe to snapshot changes. Returns an idempotent teardown. */
export function subscribeNativeHistoryState(listener: Listener): () => void {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
}

/** Read the last known snapshot (initially all-false, never null). */
export function getNativeHistorySnapshot(): NativeHistorySnapshot {
	return snapshot;
}

/**
 * Refresh the snapshot from the native engine: availability plus the Lock 3
 * revision in the same round trip. Resolves null off-shell (no shell, no
 * snapshot) and leaves the cache untouched. Rejections propagate — the
 * caller (mirror or gesture handler) reports them, never swallows them.
 */
export async function refreshNativeHistoryState(
	client: NativeHistoryClient = nativeHistoryClient,
): Promise<NativeHistorySnapshot | null> {
	if (!isNativeShell()) return null;
	const [authority, revision] = await Promise.all([
		client.undoRedoState(),
		client.storeRevision(),
	]);
	if (!authority || revision === null) return null;
	snapshot = {
		canUndo: authority.canUndo,
		canRedo: authority.canRedo,
		revision,
	};
	emit();
	return snapshot;
}
