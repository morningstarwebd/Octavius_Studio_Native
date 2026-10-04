export { browserService } from "./browser-agent-client";
// C35: `browser-agent-mount.tsx` is DELETED. It was a second panel that still
// `return null`ed when the browser was not running — the exact defect
// `browser-open-intent.test.ts` pins as fixed in the window component — and
// `editor.tsx` mounted BOTH. Two panels, one of them permanently invisible, is
// worse than one: the broken one is where a fix would be applied by mistake.
//
// `BrowserAgentWindow` is the only mount point.
export { BrowserAgentWindow } from "./browser-agent-window";
export { useEmbeddedBrowserSurface } from "./embedded-surface";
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
