// The browser activity feed's data source (C34).
//
// ## Why a bus rather than local state
//
// The requirement is that the feed reflects the agent's **actual** tool stream.
// The previous implementation logged from the window's own click handlers, which
// meant the feed showed what the *user* clicked in the panel and was silent about
// everything the agent did on its own - which is most of what it does.
//
// So the producers are the two places that really happen: the tool envelope
// (`agent-tasks.ts`), which sees every tool call the agent makes, and the window,
// which sees the results of actions the *user* took in the panel. The feed shows
// both, and says which is which.
//
// ## What is never rendered (§75)
//
// Nothing that describes the mechanism. `AXTree node #843`, `profile=deep_browser`,
// `pageStateId=page-3`, a backend node id - none of it. A person watching an agent
// work needs to know it is "Comparing candidates", not which AX node it is
// pointing at. The human-meaningful phrasing happens at the producer, where the
// intent is known, not in the renderer.

import { useEffect, useState } from "react";

/** Who produced an entry. */
export type ActivitySource = "agent" | "user" | "system";

export interface ActivityEntry {
	/** Monotonic, so React keys do not collide on two events in the same ms. */
	id: number;
	at: number;
	source: ActivitySource;
	/**
	 * A human-meaningful phase, e.g. "Comparing candidates".
	 *
	 * Never a mechanism name. `sanitise` is the last line of defence, but the
	 * producer is responsible for writing prose in the first place.
	 */
	message: string;
}

let nextId = 1;
const entries: ActivityEntry[] = [];
const listeners = new Set<(entries: ActivityEntry[]) => void>();
const MAX_ENTRIES = 40;

/**
 * Tokens that must never reach the feed.
 *
 * A blocklist rather than a formatting rule, because a rule can be forgotten at
 * the one call site that matters and a blocklist fails loudly.
 */
const MECHANISM_TOKENS = [
	/AXTree/i,
	/AX ?node/i,
	/backendNode/i,
	/backend_node/i,
	/data-octavius/i,
	/profile=\w+/i,
	/\bpage-\d+\b/,
	// A SCREAMING_SNAKE identifier: `CHORD_DENIED_BROWSER_CHROME`,
	// `STALE_PAGE`, `PERCEPTION_FAILED`. At least two segments, because a
	// one-word constant is far more likely to be a word than a mechanism.
	/\b[A-Z]{2,}(?:_[A-Z]+)+\b/,
	/\bcdp\b/i,
	/\bbrowser-use\b/i,
];

/**
 * Append an entry, dropping anything that names a mechanism.
 *
 * Returns whether the entry was kept, so a test can assert the filter works
 * rather than inferring it from a rendered list.
 */
export function pushActivity(source: ActivitySource, message: string): boolean {
	const text = String(message ?? "").trim();
	if (!text) return false;
	if (MECHANISM_TOKENS.some((pattern) => pattern.test(text))) {
		// Dropped, not rewritten. A sanitised "node #843" is still a node number,
		// and showing it in prose would teach the reader that node numbers are
		// something a person is meant to follow.
		return false;
	}
	const entry: ActivityEntry = {
		id: nextId++,
		at: Date.now(),
		source,
		message: text,
	};
	entries.unshift(entry);
	if (entries.length > MAX_ENTRIES) entries.length = MAX_ENTRIES;
	for (const listener of listeners) listener([...entries]);
	return true;
}

/** Clear the feed. Called when a run ends, so the next run starts clean. */
export function clearActivity(): void {
	entries.length = 0;
	for (const listener of listeners) listener([]);
}

/** The current entries, newest first. For tests and for non-React callers. */
export function activitySnapshot(): ActivityEntry[] {
	return [...entries];
}

/**
 * Subscribe to the feed.
 *
 * Reads the current value immediately, so a component that mounts mid-run shows
 * the history rather than starting blank and looking as though nothing happened.
 */
export function useActivity(): ActivityEntry[] {
	const [value, setValue] = useState<ActivityEntry[]>(() => [...entries]);
	useEffect(() => {
		listeners.add(setValue);
		setValue([...entries]);
		return () => {
			listeners.delete(setValue);
		};
	}, []);
	return value;
}

/**
 * Turn a tool name into something a person would say.
 *
 * The mapping is here rather than at each call site so the vocabulary is
 * consistent, and so adding a tool without a phrase is visible as a fallback to
 * the raw name - which is itself a signal that the feed is leaking mechanism.
 */
const PHRASES: Record<string, string> = {
	browser_open: "Opening the browser",
	browser_close: "Closing the browser",
	browser_perceive: "Reading the page",
	browser_observe: "Checking the page",
	browser_navigate: "Going to a page",
	browser_back: "Going back",
	browser_forward: "Going forward",
	browser_reload: "Reloading",
	browser_click: "Clicking",
	browser_double_click: "Double-clicking",
	browser_hover: "Hovering",
	browser_type: "Typing",
	browser_press: "Pressing a key",
	browser_keyboard: "Pressing keys",
	browser_scroll: "Scrolling",
	browser_select: "Choosing an option",
	browser_check: "Ticking a box",
	browser_radio: "Choosing an option",
	browser_set_slider: "Moving a slider",
	browser_set_date: "Setting a date",
	browser_drag: "Dragging",
	browser_upload: "Uploading a file",
	browser_download: "Downloading a file",
	browser_new_tab: "Opening a tab",
	browser_switch_tab: "Switching tab",
	browser_close_tab: "Closing a tab",
	browser_take_control: "You took control",
	browser_resume: "Agent resumed",
	browser_research_start: "Searching the web",
	browser_research_expand: "Checking the next source",
	browser_research_status: "Reviewing research progress",
	browser_research_takeover: "Waiting for you to clear the block",
	browser_research_acquire: "Adding a selected clip",
	browser_research_fulfill: "Checking how many clips are ready",
	browser_media_present: "Showing candidates",
	browser_media_acquire: "Adding selected clips",
	browser_media_place: "Adding to the timeline",
	browser_stop: "Stopping",
	browser_wait: "Waiting for the page",
	browser_research_discover: "Searching for more sources",
	browser_research_resume: "Checking whether the block is gone",
	browser_pause: "Paused",
	browser_authorize_action: "Authorising an action",
	browser_import: "Importing a download",
	browser_add_to_timeline: "Adding to the timeline",
	browser_runtime_version: "Checking the browser runtime",
};

export function phraseFor(tool: string): string | null {
	return PHRASES[tool] ?? null;
}

/**
 * The recycling milestone: a reused tab changing sites with no explanation
 * reads as the agent wandering off. Names the retired domain (its inspection
 * is committed evidence, not abandoned work) and the domain now loading.
 * Pure prose, no tab ids in `tab-N` form — the number is what a person sees.
 */
export function recycledTabMessage(
	tabId: string,
	fromDomain: string,
	nextDomain: string,
): string {
	const tab = tabId.replace(/^tab-/, "tab ");
	return `Reusing ${tab} (${fromDomain} inspection committed), now inspecting ${nextDomain}`;
}
