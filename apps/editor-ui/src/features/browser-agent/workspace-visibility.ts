/**
 * Browser workspace visibility — module singleton + useSyncExternalStore.
 *
 * ## Why a module store and not local state
 *
 * The navbar's **Window** menu has to open and close the browser workspace, and
 * that menu lives in a different subtree (`features/editor/menu-bar.tsx`) from the
 * panel (`features/browser-agent/browser-agent-window.tsx`). Two options existed:
 * thread a prop through the editor shell, or make it a shared store.
 *
 * A store is correct here for a reason beyond convenience: **React unmount must
 * not hide a live native browser.** If visibility were local state, closing the
 * workspace would unmount the surface `<div>`, and the surface hook's cleanup
 * issues a native hide. That is the coupling this whole phase exists to remove —
 * `docs/browser-architecture-contract.md` §4: *BrowserHost lifetime ≠ React
 * component lifetime*. A module store lets the panel render `null` freely while
 * the store remembers that the user wants the browser open, and lets the native
 * hide be an explicit consequence of closing rather than of unmounting.
 *
 * The same idiom already exists for the side-panel tab (`panels/transition-panel.tsx`),
 * so this is the codebase's own pattern rather than a new one.
 *
 * ## What this store does NOT do
 *
 * It does not create a browser. Opening the workspace asks
 * `BrowserHost::ensure` for the native host — that is a `WS_CHILD` window plus a
 * WebView2 controller, and it involves no model, no agent and no research task.
 * `BrowserAgentWindow` owns that step so the menu stays a pure intent signal.
 */
import { useSyncExternalStore } from "react";

/** Whether the user has asked for the browser workspace to be on screen. */
let _open = false;
const _listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
	_listeners.add(listener);
	return () => {
		_listeners.delete(listener);
	};
}

function emit(): void {
	for (const listener of _listeners) listener();
}

/** Current intent. Read through {@link useBrowserWorkspaceOpen}. */
export function isBrowserWorkspaceOpen(): boolean {
	return _open;
}

/**
 * Show or hide the workspace.
 *
 * Idempotent: a second call with the same value does not notify, so a menu
 * checkbox and the panel's own Hide button cannot fight by each re-rendering.
 */
export function setBrowserWorkspaceOpen(next: boolean): void {
	if (next === _open) return;
	_open = next;
	emit();
}

/** Toggle, for the navbar menu item. */
export function toggleBrowserWorkspace(): void {
	setBrowserWorkspaceOpen(!_open);
}

/**
 * Subscribe to the workspace's open/closed intent.
 *
 * The server snapshot is the same value: this store is client-only by nature —
 * there is no second Octavius process whose answer would differ.
 */
export function useBrowserWorkspaceOpen(): boolean {
	return useSyncExternalStore(subscribe, isBrowserWorkspaceOpen, () => false);
}
