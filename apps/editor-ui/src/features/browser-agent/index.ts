export { browserService } from "./browser-agent-client";
// C35: `browser-agent-mount.tsx` is DELETED. It was a second panel that still
// `return null`ed when the browser was not running — the exact defect
// `browser-open-intent.test.ts` pins as fixed in the window component — and
// `editor.tsx` mounted BOTH. Two panels, one of them permanently invisible, is
// worse than one: the broken one is where a fix would be applied by mistake.
//
// `BrowserAgentWindow` is the only mount point.
export { BrowserAgentWindow } from "./browser-agent-window";
export { BrowserDiagnosticsPanel } from "./browser-diagnostics-panel";
export {
	fetchDiagEvents,
	fetchDiagSnapshot,
	newEnsureCorrelation,
} from "./browser-diagnostics";
export type {
	BrowserDiagRecord,
	BrowserDiagSnapshot,
	BrowserNativeSnapshot,
} from "./browser-diagnostics";
export { useEmbeddedBrowserSurface } from "./embedded-surface";
// The navbar's Window menu toggles the browser workspace from a different
// subtree, so open/closed intent lives in a module store rather than in the
// panel's local state. See the file header for why unmount must not own it.
export {
	closeBrowserWorkspace,
	isBrowserWorkspaceMinimized,
	isBrowserWorkspaceOpen,
	isBrowserWorkspaceVisible,
	restoreBrowserWorkspace,
	setBrowserWorkspaceMinimized,
	setBrowserWorkspaceOpen,
	toggleBrowserWorkspace,
	useBrowserWorkspaceMinimized,
	useBrowserWorkspaceOpen,
	useBrowserWorkspaceVisible,
} from "./workspace-visibility";
export type { EmbeddedSession } from "./browser-agent-client";
export { ownershipView } from "./ownership";
export type { OwnershipState, OwnershipView } from "./ownership";
export {
	clearActivity,
	phraseFor,
	pushActivity,
	useActivity,
} from "./activity-feed";
export type { ActivityEntry, ActivitySource } from "./activity-feed";
export * from "./types";
