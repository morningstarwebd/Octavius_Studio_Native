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
 * `docs/20_SUBSYSTEM_SPECS/browser-agent/browser-architecture-contract.md` §4: *BrowserHost lifetime ≠ React
 * component lifetime*. A module store lets the panel render `null` freely while
 * the store remembers that the user wants the browser open, and lets the native
 * hide be an explicit consequence of closing rather than of unmounting.
 *
 * The same idiom already exists for the side-panel tab (`panels/transition-panel.tsx`),
 * so this is the codebase's own pattern rather than a new one.
 *
 * ## Open vs minimized vs visible
 *
 * The Window menu checkbox, the panel's own close/minimize buttons, the restore
 * pill and the Escape key all read ONE intent: `isBrowserWorkspaceVisible()`.
 * `open` says the workspace exists; `minimized` says it is collapsed to the
 * restore pill. Visible = open && !minimized. Every control inverts the same
 * value, so the tick can never disagree with the panel: closing (by menu, by
 * the panel X, or by native death) unchecks the tick, and restoring (by menu,
 * by pill, or by Escape) rechecks it.
 *
 * ## What this store does NOT do
 *
 * It does not create a browser. Opening the workspace asks
 * `BrowserHost::ensure` for the native host — that is a `WS_CHILD` window plus a
 * WebView2 controller, and it involves no model, no agent and no research task.
 * `BrowserAgentWindow` owns that step so the menu stays a pure intent signal.
 */
import { useSyncExternalStore } from "react";

/** Whether the user has asked for the browser workspace to exist. */
let _open = false;
/** Whether the existing workspace is collapsed to the restore pill. */
let _minimized = false;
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

/** Current open intent. Prefer {@link isBrowserWorkspaceVisible} for the tick. */
export function isBrowserWorkspaceOpen(): boolean {
	return _open;
}

/** Whether the workspace is currently collapsed to the restore pill. */
export function isBrowserWorkspaceMinimized(): boolean {
	return _minimized;
}

/**
 * What the Window menu checkbox shows: the browser is actually on screen.
 * Close, minimize, native death all clear this; restore paths all set it.
 */
export function isBrowserWorkspaceVisible(): boolean {
	return _open && !_minimized;
}

/**
 * Show or hide the workspace.
 *
 * Idempotent: a second call with the same value does not notify, so a menu
 * checkbox and the panel's own Hide button cannot fight by each re-rendering.
 * Opening always clears `minimized`, so a tick-on after a minimize restores
 * instead of reopening into a collapsed pill.
 */
export function setBrowserWorkspaceOpen(next: boolean): void {
	if (next === _open) return;
	_open = next;
	if (next) _minimized = false;
	emit();
}

/** Collapse (`true`) or expand (`false`) the open workspace to the pill. */
export function setBrowserWorkspaceMinimized(next: boolean): void {
	if (next === _minimized) return;
	_minimized = next;
	emit();
}

/** Toggle, for the navbar menu item. Kept for compat; prefer visible-based helpers. */
export function toggleBrowserWorkspace(): void {
	if (isBrowserWorkspaceVisible()) {
		closeBrowserWorkspace();
	} else {
		restoreBrowserWorkspace();
	}
}

/**
 * Close the workspace from any control (menu tick-off, panel X).
 * The native hide itself is issued by `BrowserAgentWindow`, never here.
 */
export function closeBrowserWorkspace(): void {
	if (!_open && !_minimized) return;
	_open = false;
	_minimized = false;
	emit();
}

/**
 * Bring the workspace back from any control (menu tick-on, pill, Escape,
 * agent-open event). Uncollapse included: restoring a minimized workspace
 * shows it, it never reopens into the pill.
 */
export function restoreBrowserWorkspace(): void {
	if (_open && !_minimized) return;
	_open = true;
	_minimized = false;
	emit();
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

/** Subscribe to the minimized flag (menu tick + pill label re-render on it). */
export function useBrowserWorkspaceMinimized(): boolean {
	return useSyncExternalStore(
		subscribe,
		isBrowserWorkspaceMinimized,
		() => false,
	);
}

/** Subscribe to the derived visible value for the menu checkbox. */
export function useBrowserWorkspaceVisible(): boolean {
	return useSyncExternalStore(
		subscribe,
		isBrowserWorkspaceVisible,
		() => false,
	);
}
