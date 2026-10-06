import type { BrowserReadiness } from "./browser-agent-client";
import type { BrowserStatus } from "./types";

/**
 * The embedded host's lifecycle, as the React panel needs to reason about it.
 *
 * `status()` is introspection: it answers "is the browser up *right now*", and a
 * panel is free to ask whenever it likes. It is NOT a mechanism. A panel that
 * asks once on mount and then trusts the answer is the whole invisible-browser
 * bug, because nothing was left telling it when the answer changed — Agent X
 * opens the browser through native, the panel never hears about it, and it keeps
 * rendering nothing while a real browser sits behind the editor driving itself.
 *
 * So the rule this module exists to make explicit: `running` is derived from the
 * host's liveness, and every liveness edge arrives as an event. Nothing here
 * reaches for the browser, opens it, or decides *what* the user is doing — it
 * only reconciles a snapshot with the stream.
 */

/** One tab in the authoritative view stream. */
export interface HostViewTab {
	id: string;
	/** What the page said, or `null`. A meaningful answer — see `displayTitle`. */
	title?: string | null;
	url?: string | null;
	/**
	 * What the tab strip should render, and never an id.
	 *
	 * The view stream probes only the active tab — one probe per snapshot, not
	 * one per tab — so an inactive tab's `title` is `null` by design. Without a
	 * native-decided label the panel had nothing honest left to render but the
	 * tab id, which is how `tab-1` ended up in the tab strip. Native owns the
	 * fallback chain; this module must not grow one.
	 */
	displayTitle?: string | null;
	state?: "new" | "loading" | "ready" | "error";
}

/** The subset of the native host payload the panel's rendering depends on. */
export interface HostStateLike {
	/** Whether native currently has a controller on the child window. */
	live: boolean;
	/** The document URL, when native could read one. */
	url?: string | null;
	/** The document title, when native could read one. */
	title?: string | null;
	/** Session generation: a browser that restarted underneath the panel. */
	sessionGeneration?: number;
	/** View sequence: bumped on every structural mutation. */
	viewSeq?: number;
	/** Every tab, active first. */
	tabs?: HostViewTab[];
	/** The visible tab's id. */
	activeTabId?: string | null;
	/**
	 * First-open lifecycle stage, owned by native.
	 *
	 * `live` says a controller is attached; this says whether the browser can
	 * be touched. The panel gates its "starting" state on this, not on `live`.
	 */
	readiness?: BrowserReadiness | null;
	/**
	 * A sensitive request is waiting for the human on the active tab. Native owns
	 * it; the panel renders Take Control and never lets the agent answer.
	 */
	waitingForUser?: boolean;
}

/** What the panel has already rendered, for stale-snapshot rejection. */
export interface HostViewCursor {
	generation: number;
	seq: number;
}

/**
 * Whether a view snapshot is newer than everything the panel rendered.
 *
 * Tauri events, navigation completions and React reloads race: without this,
 * a snapshot minted before the latest mutation can arrive after it and
 * resurrect a stale URL or tab set (the `about:blank`-while-on-DuckDuckGo
 * class of bug). Returns the cursor to store when accepted, `null` when the
 * snapshot must be dropped. A newer generation always wins and resets the
 * sequence comparison — nothing cached about the old browser addresses
 * anything anymore.
 */
export function acceptHostView(
	host: HostStateLike,
	last: HostViewCursor | null,
): HostViewCursor | null {
	const generation = host.sessionGeneration ?? 0;
	const seq = host.viewSeq ?? 0;
	if (last) {
		if (generation < last.generation) return null;
		if (generation === last.generation && seq <= last.seq) return null;
	}
	return { generation, seq };
}

function emptyStatus(): BrowserStatus {
	return {
		running: false,
		protocolVersion: "",
		sessionId: null,
		surfaceId: null,
		browserInstanceId: null,
		profileId: null,
		cdpUrl: null,
		observation: null,
	};
}

/**
 * Fold one host lifecycle event into the panel's status.
 *
 * `current` is the snapshot from mount, and it is allowed to be `null` (the panel
 * hydrates asynchronously) or badly stale (`running: false` while a browser has
 * been open for minutes). Neither case may produce a status that hides a live
 * browser, which is why a `null` base is synthesized instead of bailing out —
 * bailing out is how the panel used to end up rendering `null` forever.
 *
 * The observation is deliberately left alone: it is owned by the page stream,
 * and an open/close edge knows nothing about the page that was there.
 */
export function applyHostState(
	current: BrowserStatus | null,
	host: HostStateLike,
): BrowserStatus {
	const base = current ?? emptyStatus();
	return { ...base, running: host.live };
}

/**
 * What the panel says while the browser is not yet interactive.
 *
 * One honest stage instead of a permanent "starting…". A browser stuck at
 * `host_ready` has no bounds, and stuck at `visible` has a page that never
 * answers — those are different failures with different fixes, and collapsing
 * them into one spinner is how "the browser is black" stays undiagnosable.
 * `null` when the browser is interactive: there is nothing to say.
 */
export function readinessLabel(host: HostStateLike): string | null {
	switch (host.readiness) {
		case "interactive":
		case undefined:
		case null:
			return null;
		case "closed":
			return "Browser closed";
		case "starting":
			return "Starting the browser…";
		case "host_ready":
			return "Browser is up — placing the page…";
		case "surface_ready":
			return "Page placed — bringing it on screen…";
		case "visible":
			return "Waiting for the page to respond…";
	}
}

/** Whether the panel may stop saying "starting" and treat the browser as usable. */
export function isInteractive(host: HostStateLike): boolean {
	return host.readiness === "interactive";
}

/**
 * Whether the panel should report a surface rectangle right now.
 *
 * The native child window is painted into whatever rectangle React last
 * reported. A rectangle reported while the surface element was not on screen —
 * or never reported at all, because the surface only exists once the panel
 * renders — leaves the browser either painted over the editor or never placed at
 * all. `running` is a term here precisely because the surface mounts *after* the
 * panel decides it is running: gate on the panel's own visibility alone and the
 * hook's effect runs once against a `null` element, its dependencies never
 * change, and nothing is ever reported.
 */
export function shouldReportSurface(state: {
	running: boolean;
	hidden: boolean;
	minimized: boolean;
}): boolean {
	return state.running && !state.hidden && !state.minimized;
}
