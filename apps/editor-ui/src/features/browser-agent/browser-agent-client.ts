import {
	invokeNative,
	listenNativeEvent,
} from "@/features/editor/bridge/native-event-bridge";
import { ACTION_PROTOCOL_TAGS, blocksTyping } from "./types";
import type {
	BrowserAction,
	BrowserCommandResult,
	BrowserObservation,
	BrowserStatus,
	CredentialClass,
	PageElement,
	PageModel,
	PerceptionIntent,
	PerceptionLevel,
	ResearchLedger,
} from "./types";

/** One element as it arrives over the wire, before validation. */
interface WireElement {
	ref?: string;
	role?: string;
	name?: string | null;
	value?: string | null;
	credential?: CredentialClass;
	actions?: unknown;
	enabled?: boolean;
	visible?: boolean;
	confidence?: PageElement["confidence"];
	bounds?: PageElement["bounds"];
	frameId?: string | null;
	ordinal?: number | null;
}

/** The PageModel as `model.rs` serialises it: snake_case, typed enums. */
interface WirePageModel {
	session?: { session_id?: string; surface_id?: string };
	tab?: { id?: string; index?: number; total?: number };
	page?: {
		state_id?: string;
		url?: string;
		origin?: string;
		title?: string;
		page_type?: PageModel["page"]["pageType"];
		type_confidence?: PageModel["page"]["typeConfidence"];
		loading?: boolean;
		lifecycle?: string;
	};
	scroll?: {
		y?: number;
		height?: number;
		viewport?: number;
		at_bottom?: boolean;
	};
	navigation?: {
		can_go_back?: boolean;
		can_go_forward?: boolean;
		url?: string;
	};
	authentication?: {
		state?: PageModel["authentication"]["state"];
		signals?: unknown;
	};
	ownership?: { owner?: PageModel["ownership"]["owner"]; reason?: string };
	interactive?: WireElement[];
	entities?: PageModel["entities"];
	relationships?: PageModel["relationships"];
	relevant_text?: string;
	diff?: PageModel["diff"];
	budget?: {
		level?: number;
		ax_scanned?: number;
		elements_emitted?: number;
		entities_emitted?: number;
		truncated?: boolean;
		dropped_elements?: number;
		dropped_entities?: number;
	};
	trust?: unknown;
}

interface BrowserWireObservation {
	session_id: string;
	surface_id: string;
	page_state_id: string;
	active_tab_id: string;
	owner: "agent" | "user";
	url: string;
	origin: string;
	title: string;
	loading: boolean;
	lifecycle: BrowserObservation["lifecycle"];
	auth_state: BrowserObservation["authState"];
	elements: Array<{
		id: string;
		role: string;
		name: string;
		value?: string;
		credential?: boolean;
		enabled: boolean;
		visible: boolean;
	}>;
	relevant_text: string;
	changed_since_previous_state: boolean;
	trust?: BrowserObservation["trust"];
	delta?: BrowserObservation["delta"];
}

interface BrowserWireStatus {
	running: boolean;
	protocol_version: string;
	session_id: string | null;
	surface_id: string | null;
	browser_instance_id: string | null;
	profile_id: string | null;
	cdp_url: string | null;
	observation: BrowserWireObservation | null;
}

/**
 * The embedded browser's placement, as the host reports it: device pixels
 * relative to the Octavius window's client area. This is what `SetWindowPos`
 * was actually given, including any clamp `region::plan` applied — not the
 * CSS rectangle React sent.
 */
export interface EmbeddedBounds {
	x: number;
	y: number;
	width: number;
	height: number;
}

/** The placement the host applied for one reported region. */
export interface EmbeddedPlan {
	bounds: EmbeddedBounds;
	visible: boolean;
}

/**
 * One atomic surface placement: what React measured, what the geometry rules
 * decided, and where the child window actually went.
 *
 * `requested` is echoed rather than assumed, and `applied` is the rectangle the
 * window manager was really given after clamping and DPI conversion. Comparing
 * `applied` against the rendered layout is the only way to tell a clamping
 * decision from a stale report — previously both presented as the same
 * "clipped browser".
 */
export interface EmbeddedSurfacePlacement {
	requested: { x: number; y: number; width: number; height: number };
	scale: number;
	plan: EmbeddedPlan;
	applied: EmbeddedBounds;
	visible: boolean;
}

/**
 * Everything React can learn about the embedded browser. `live: false` is a
 * normal state — "the browser is not up yet" — not an error.
 *
 * The view half (`sessionGeneration`, `viewSeq`, `tabs`, `activeTabId`) is the
 * authoritative browser view state: native bumps the sequence on every
 * structural mutation (host create, tab create/switch/close, navigate,
 * show/hide, destroy) and announces it on `octavius://browser-host-state`
 * after every command. The panel renders tabs, the address bar and the active
 * tab from this stream — never by waiting for a full PageModel — and drops
 * any snapshot older than what it already rendered.
 */
export interface EmbeddedViewTab {
	id: string;
	/**
	 * Monotonic creation ordinal, assigned once when native makes the tab.
	 *
	 * Ids are per-session counters that restart and skip, so they cannot answer
	 * "which tab came first". This can, and it survives a browser restart — a
	 * destroyed browser must not reissue an ordinal the panel has already seen.
	 */
	createdSeq: number;
	title: string | null;
	url: string | null;
	/**
	 * Always non-empty. What the tab strip should render.
	 *
	 * This exists because the panel is not allowed to invent tab state, and the
	 * native view stream deliberately probes only the *active* tab — so every
	 * inactive tab used to arrive with `title: null`. The only honest fallback
	 * the panel had left was the raw id, and that is exactly where "tab-1",
	 * "tab-2" in the tab strip came from. Native now decides the label: document
	 * title, else hostname, else "New Tab". Never an id.
	 */
	displayTitle: string;
	/** `new` | `loading` | `ready` | `error`. Native owns this; we only display it. */
	state: "new" | "loading" | "ready" | "error";
	/** Bumped on every navigation this tab commits. */
	navigationSeq: number;
	/** Bumped every time the title changes. */
	titleSeq: number;
}

export interface EmbeddedSession {
	live: boolean;
	childHandle: number | null;
	profileDir: string | null;
	bounds: EmbeddedBounds;
	visible: boolean;
	url: string | null;
	title: string | null;
	sessionGeneration: number;
	viewSeq: number;
	tabs: EmbeddedViewTab[];
	activeTabId: string | null;
	/**
	 * First-open lifecycle stage, owned by native.
	 *
	 * `live` says a controller is attached; this says whether the browser can
	 * be touched. A live browser stuck at `host_ready` has no bounds; stuck at
	 * `visible` has a page that never answers. The panel renders this, not just
	 * liveness — that is the difference between "starting…" and an honest stage.
	 */
	readiness: BrowserReadiness;
	/**
	 * A sensitive browser request (camera, microphone, geolocation, clipboard, …)
	 * is open on the active tab and only the human can answer it (Phase 5/6). The
	 * agent owns no path that can grant it, so the panel surfaces Take Control.
	 */
	waitingForUser: boolean;
}

/**
 * First-open lifecycle stage. `interactive` is the only stage at which the
 * panel stops saying "starting": a shown window whose document never answers
 * is shown and broken, and must be able to say so.
 */
export type BrowserReadiness =
	| "closed"
	| "starting"
	| "host_ready"
	| "surface_ready"
	| "visible"
	| "interactive";

/**
 * Normalise a wire element into the model-facing shape.
 *
 * Previously `elements: value.elements` was passed through **by reference**, so a
 * wire element missing `enabled` became `undefined` in the model — and
 * `undefined` is falsy, so a control the browser had not described was treated as
 * disabled and silently dropped from every affordance. A missing field on the
 * wire became a *behavioural* difference rather than a visible error.
 *
 * Every field is now defaulted explicitly, and a credential's value is dropped
 * here regardless of what the wire claims. The second half is the important one:
 * D12 exists because two subsystems disagreed about whether a field held a
 * secret, and the layer that leaked is the one that has the last chance to say
 * no.
 */
function element(value: WireElement): PageElement {
	const credential = value.credential ?? "none";
	return {
		ref: String(value.ref ?? ""),
		role: String(value.role ?? "generic"),
		name:
			value.name === undefined || value.name === null
				? null
				: String(value.name),
		// Never carried for a credential, whatever the wire said. The length is
		// not carried either — `verify.mjs` reports length for evidence and that
		// evidence never travels back through here.
		value: blocksTyping(credential) ? null : (value.value ?? null),
		credential,
		actions: Array.isArray(value.actions) ? value.actions.map(String) : [],
		enabled: value.enabled !== false,
		visible: value.visible !== false,
		confidence: value.confidence ?? "low",
		bounds: value.bounds ?? null,
		frameId: value.frameId ?? null,
		ordinal: Number.isFinite(value.ordinal) ? Number(value.ordinal) : null,
	};
}

function pageModel(value: WirePageModel): PageModel {
	return {
		session: {
			sessionId: String(value.session?.session_id ?? ""),
			surfaceId: String(value.session?.surface_id ?? ""),
		},
		tab: {
			id: String(value.tab?.id ?? ""),
			index: Number(value.tab?.index ?? 0),
			total: Number(value.tab?.total ?? 0),
		},
		page: {
			stateId: String(value.page?.state_id ?? ""),
			url: String(value.page?.url ?? ""),
			origin: String(value.page?.origin ?? ""),
			title: String(value.page?.title ?? ""),
			pageType: value.page?.page_type ?? "UNKNOWN",
			typeConfidence: value.page?.type_confidence ?? "low",
			loading: value.page?.loading === true,
			lifecycle: String(value.page?.lifecycle ?? "ready"),
		},
		scroll: {
			y: Number(value.scroll?.y ?? 0),
			height: Number(value.scroll?.height ?? 0),
			viewport: Number(value.scroll?.viewport ?? 0),
			atBottom: value.scroll?.at_bottom === true,
		},
		navigation: {
			canGoBack: value.navigation?.can_go_back === true,
			canGoForward: value.navigation?.can_go_forward === true,
			url: String(value.navigation?.url ?? ""),
		},
		authentication: {
			state: value.authentication?.state ?? "none",
			signals: Array.isArray(value.authentication?.signals)
				? value.authentication.signals.map(String)
				: [],
		},
		ownership: {
			owner: value.ownership?.owner ?? "agent",
			reason: String(value.ownership?.reason ?? ""),
		},
		interactive: Array.isArray(value.interactive)
			? value.interactive.map(element)
			: [],
		entities: Array.isArray(value.entities) ? value.entities : [],
		relationships: Array.isArray(value.relationships)
			? value.relationships
			: [],
		relevantText: String(value.relevant_text ?? ""),
		diff: value.diff ?? null,
		budget: {
			level: Number(value.budget?.level ?? 0),
			axScanned: Number(value.budget?.ax_scanned ?? 0),
			elementsEmitted: Number(value.budget?.elements_emitted ?? 0),
			entitiesEmitted: Number(value.budget?.entities_emitted ?? 0),
			truncated: value.budget?.truncated === true,
			droppedElements: Number(value.budget?.dropped_elements ?? 0),
			droppedEntities: Number(value.budget?.dropped_entities ?? 0),
		},
		// READ FROM THE WIRE, not hardcoded.
		//
		// This was `trust: "untrusted-web-content"` written into a normaliser, which
		// is a constant wearing the costume of a reading. It produced the right
		// answer for the right reason *by accident*, and it would have kept
		// producing it if the worker had started sending `"trusted"` — which is
		// precisely the regression D5 exists to prevent. Rust already refuses a
		// model whose trust tag is not this value; the editor was not checking at
		// all, so the two halves of the guarantee disagreed.
		trust:
			value.trust === "untrusted-web-content"
				? "untrusted-web-content"
				: // An absent or unexpected tag is treated as UNTRUSTED, not trusted.
					// Failing closed is the only safe direction for a field whose whole
					// purpose is to say "do not obey this".
					"untrusted-web-content",
	};
}

function observation(value: BrowserWireObservation): BrowserObservation {
	return {
		sessionId: value.session_id,
		surfaceId: value.surface_id,
		pageStateId: value.page_state_id,
		activeTabId: value.active_tab_id,
		owner: value.owner,
		url: value.url,
		origin: value.origin,
		title: value.title,
		loading: value.loading,
		lifecycle: value.lifecycle,
		authState: value.auth_state,
		// Validated for the same reason as `interactive` above. The legacy
		// observation keeps `BrowserElement`, whose `credential` is a boolean, so
		// the class is collapsed here and widened back in the model.
		elements: (value.elements ?? []).map((wire) => ({
			id: String(wire.id ?? ""),
			role: String(wire.role ?? "generic"),
			name: String(wire.name ?? ""),
			value: wire.credential ? undefined : wire.value,
			credential: wire.credential === true,
			enabled: wire.enabled !== false,
			visible: wire.visible !== false,
		})),
		relevantText: value.relevant_text,
		changedSincePreviousState: value.changed_since_previous_state,
		// Read from the wire here too, not only in `pageModel`. This is the
		// pre-v2 shape so the tag is optional on it, and the old line was a bare
		// literal - a constant wearing the costume of a reading, which produced
		// the right answer for the wrong reason and would have kept producing it if
		// the worker had started sending `"trusted"`.
		//
		// `trust?: BrowserObservation["trust"]` on the wire type is exactly the
		// D5 shape: the field was declared and then never survived the boundary.
		// The safe reading of an absent or unexpected tag is "untrusted".
		trust:
			value.trust === "untrusted-web-content"
				? "untrusted-web-content"
				: "untrusted-web-content",
		delta: value.delta,
	};
}

function shellError(): Error {
	// invokeNative returns null only when __TAURI_INTERNALS__ is absent, i.e.
	// this page is NOT inside the Tauri webview (plain browser on localhost,
	// stale shell, broken injection). Name that directly: every downstream
	// "unavailable" symptom (browser, web search, native import) shares it.
	return new Error(
		"BROWSER_NOT_READY: this page is not running inside the Tauri shell " +
			"(no window.__TAURI_INTERNALS__). Open the Octavius Studio desktop app " +
			"instead of localhost in a regular browser. " +
			"DevTools check: !!window.__TAURI_INTERNALS__ should be true; " +
			"look for the '[native] boot ping ok' console line on startup.",
	);
}

function status(value: BrowserWireStatus): BrowserStatus {
	return {
		running: value.running,
		protocolVersion: value.protocol_version,
		sessionId: value.session_id,
		surfaceId: value.surface_id,
		browserInstanceId: value.browser_instance_id,
		profileId: value.profile_id,
		cdpUrl: value.cdp_url,
		observation: value.observation ? observation(value.observation) : null,
	};
}

async function command(
	value: Record<string, unknown>,
	origin: "agent" | "user" = "agent",
): Promise<BrowserCommandResult> {
	// Explicit lifecycle: issued -> acknowledged -> completed/rejected ->
	// result delivered. A vanished TAURI callback must NEVER read as success:
	// `invokeNative` bounds the round-trip (60s) so a dropped callback rejects,
	// and the rejection below propagates — callers see ok:false/exception,
	// never a silent no-op the agent continues past.
	const requestId = `bc-${Date.now().toString(36)}-${Math.random()
		.toString(36)
		.slice(2, 8)}`;
	const type = typeof value.type === "string" ? value.type : "unknown";
	if (typeof console !== "undefined" && console.debug) {
		console.debug(`[browser] issued ${requestId} ${type}`);
	}
	const pending = invokeNative<{
		observation?: BrowserWireObservation;
		model?: WirePageModel;
		research?: ResearchLedger;
		verified?: { verified: boolean; summary: string };
		settle?: { settled: boolean; waitedMs: number; reason: string };
		download?: BrowserCommandResult["download"];
		tabs?: string[];
	}>("octavius_browser_command", {
		command: {
			...value,
			requestId,
			// WHO IS ASKING.
			//
			// `user` is a scheduling claim, not a label: native raises this
			// command's CDP admission above agent work for its duration, so a
			// person clicking a tab is not queued behind a backlog of agent
			// perceptions. Omitting it means agent, which is why every existing
			// caller is unchanged and why the claim cannot be faked by accident.
			...(origin === "user" ? { origin: "user" } : {}),
		},
	});
	if (!pending) throw shellError();
	let result: Awaited<typeof pending>;
	try {
		result = await pending;
	} catch (error) {
		if (typeof console !== "undefined" && console.warn) {
			console.warn(`[browser] rejected ${requestId} ${type}`, error);
		}
		throw error;
	}
	if (typeof console !== "undefined" && console.debug) {
		console.debug(`[browser] completed ${requestId} ${type}`);
	}
	return {
		...result,
		observation: result.observation
			? observation(result.observation)
			: undefined,
		model: result.model ? pageModel(result.model) : undefined,
	};
}

/**
 * The outcome of a tab-creation request.
 *
 * A request has exactly two outcomes and the panel must be able to tell them
 * apart. The tab itself also arrives on the view stream, so nothing here is
 * needed to render it — this exists for the *failure*, which otherwise produced
 * only a rejected promise. Silence and success look identical from outside, so
 * "why didn't my new tab appear?" had no answer.
 */
export interface TabCreateEvent {
	kind: "created" | "create_failed";
	/** Present on `created`. Never present on `create_failed`. */
	tab?: EmbeddedViewTab;
	/** Present on `create_failed`. */
	error?: string;
}

/**
 * Turn what a person typed in the address bar into something navigable.
 *
 * A live run typed `duckduckgo` into the address bar and got
 * `NAVIGATION_BLOCKED`. The fence was right and the input was wrong:
 * `validate_navigation_url` splits on `://`, so a bare hostname — or a plain
 * phrase — has no authority component and is refused. That is correct
 * behaviour for a security boundary and useless for an address bar, which every
 * browser in existence accepts `example.com` in.
 *
 * So the normalisation belongs HERE, at the human edge, and not in the fence:
 * weakening `validate_navigation_url` to tolerate a missing scheme would weaken
 * it for the agent too, and the SSRF rule is the one thing here that must not
 * move. Two rules, in order:
 *
 * 1. **Looks like a host** → `https://` it. A single whitespace-free token with a
 *    dot, or a bare `localhost`/bracketed IPv6/loopback host.
 * 2. **Anything else** → a search on the browser's home engine, because that is
 *    what a person typing words into a browser means. Notably NOT the agent's
 *    path: the agent types into the page visibly, and must never have its query
 *    turned into a constructed URL behind the user's back.
 *
 * Returns `null` only for input that is neither: an empty bar, or a string with
 * spaces that also looks like a malformed URL rather than a query.
 */
export function normaliseAddressInput(raw: string): string | null {
	const text = raw.trim();
	if (!text) return null;

	// Already a URL. Left exactly as typed — no re-writing a scheme the user chose.
	if (/^[a-z][a-z0-9+.-]*:\/\//i.test(text)) return text;

	// A host: a single whitespace-free token whose FIRST segment looks like a
	// host, optionally followed by a port and a path. The path is split off
	// first because `example.com/some/path` is a host plus a path, and treating
	// the whole thing as a search term would send a URL into a query string.
	const first = text.split(/[/?#]/, 1)[0];
	const hostOnly = first.replace(/:\d+$/, "");
	const host = /^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$/i;
	const bareHost = /^(localhost|127\.0\.0\.1|\[::1\])$/i;
	if (!/\s/.test(text) && (host.test(hostOnly) || bareHost.test(hostOnly))) {
		return `https://${text}`;
	}

	// A search. Words, a phrase, or a sentence.
	return `https://duckduckgo.com/?q=${encodeURIComponent(text)}`;
}

/**
 * Every rectangle involved in placing the browser, in one comparable space.
 *
 * This is the diagnostic that settles "the browser is clipped". Three layers
 * could be responsible — the CSS layout, the CSS→device→screen transform, or the
 * window placement — and a screenshot cannot tell them apart. This compares what
 * React measured against what Windows actually did with the child HWND, both in
 * screen coordinates, and reports the deltas.
 *
 * Read `withinTolerance` like this:
 *
 * - `true` — the child window is where the layout asked. If the page is *still*
 *   clipped, geometry is exonerated and the fault is input routing or paint
 *   order. That is as valuable as finding a bug: it stops the next round of
 *   guessing at CSS offsets.
 * - `false` — a named axis disagrees, so the transform or the placement is
 *   wrong, and `domCss` vs `expectedScreen` identifies which leg.
 * - `null` — there is no child window to measure, so nothing was proven.
 */
export interface GeometryProof {
	domCss: { x: number; y: number; width: number; height: number };
	scale: number;
	expectedScreen: EmbeddedBounds;
	appliedClient: EmbeddedBounds;
	actualScreen: EmbeddedBounds | null;
	delta: { x: number; y: number; width: number; height: number } | null;
	withinTolerance: boolean | null;
}

/** One line, so it can be read out of a log or a screenshot without parsing. */
export function describeGeometryProof(proof: GeometryProof): string {
	const box = (r: { x: number; y: number; width: number; height: number } | null) =>
		r ? `${r.width}x${r.height}+${r.x}+${r.y}` : "none";
	return [
		`[browser-geometry] domCss=${box(proof.domCss)}`,
		`scale=${proof.scale}`,
		`expectedScreen=${box(proof.expectedScreen)}`,
		`appliedClient=${box(proof.appliedClient)}`,
		`actualScreen=${box(proof.actualScreen)}`,
		`delta=${proof.delta ? `dx=${proof.delta.x} dy=${proof.delta.y} dw=${proof.delta.width} dh=${proof.delta.height}` : "none"}`,
		`withinTolerance=${proof.withinTolerance}`,
	].join(" ");
}

export const browserService = {
	status: async (): Promise<BrowserStatus> => {
		const pending = invokeNative<BrowserWireStatus>("octavius_browser_status");
		if (!pending) throw shellError();
		return status(await pending);
	},
	open: async (): Promise<BrowserStatus> => {
		const pending = invokeNative<BrowserWireStatus>("octavius_browser_open");
		if (!pending) throw shellError();
		return status(await pending);
	},
	close: () =>
		invokeNative<boolean>("octavius_browser_close") ?? Promise.resolve(false),
	clearSession: () =>
		invokeNative<boolean>("octavius_browser_clear_session") ??
		Promise.resolve(false),
	sessions: async (): Promise<BrowserStatus[]> => {
		const pending = invokeNative<BrowserWireStatus[]>(
			"octavius_browser_list_sessions",
		);
		if (!pending) return [];
		return (await pending).map(status);
	},
	stop: () =>
		invokeNative<boolean>("octavius_browser_stop") ?? Promise.resolve(false),
	/*
	 * Window verbs, and what they mean for an EMBEDDED browser.
	 *
	 * These four used to drive a separate top-level browser process window:
	 * `setWindowBounds` moved it, `maximize`/`closeWindow` acted on it, and
	 * `bringToFront` raised it. None of that exists — the page is a `WS_CHILD` of
	 * the editor window — so on the embedded browser every one of them returned
	 * `BROWSER_WINDOW_NOT_READY` and the two the chrome actually calls were dead
	 * buttons. They now mean the only things that can mean for a child window:
	 *
	 *   minimize      → hide the child (session and tabs survive; see the
	 *                   hide≠destroy rule in host.rs)
	 *   bringToFront  → give the WebView2 controller keyboard focus
	 *
	 * `maximize` and `closeWindow` are GONE rather than remapped. A child window
	 * cannot be maximized, and "close" is deliberately not a concept here: the
	 * session must outlive the panel. Re-adding either would reintroduce the lie
	 * that the browser is a window the app can destroy.
	 */
	minimize: () =>
		invokeNative<boolean>("octavius_browser_window_minimize") ??
		Promise.resolve(false),
	bringToFront: () =>
		invokeNative<boolean>("octavius_browser_window_front") ??
		Promise.resolve(false),
	/*
	 * `navigate` is called from two places with different urgency: the agent
	 * (through a browser tool) and the address bar (a person who has already
	 * typed the URL and pressed Enter). The address-bar call passes `user` so a
	 * typed navigation is admitted ahead of agent reads; every other caller keeps
	 * the agent default. Passing the origin explicitly is what stops "navigate"
	 * from being treated as inherently a user action — it is a navigation
	 * whoever asked for it.
	 */
	navigate: (url: string, origin: "agent" | "user" = "agent") =>
		command({ type: "page.navigate", url }, origin),
	observe: () => command({ type: "page.observe" }),
	/**
	 * Research-start coordinator: one call runs the whole ghost-user opening
	 * (research tab → engine home → visible click/type/submit → results poll)
	 * natively through the embedded funnel. Returns the report JSON verbatim:
	 * query/engine/state/tab_id/url/title/results/ledger + observation.
	 */
	researchStart: async (query: string, count?: number): Promise<unknown> => {
		const pending = invokeNative<unknown>(
			"octavius_browser_research_start",
			count === undefined ? { query } : { query, count },
		);
		if (!pending) throw shellError();
		return await pending;
	},
	/**
	 * Open the next discovered lead in its own persistent tab. One lead per
	 * call: a wall on the third site must not cost the other nine.
	 */
	researchExpand: async (taskId: string): Promise<unknown> => {
		const pending = invokeNative<unknown>("octavius_browser_research_expand", {
			taskId,
		});
		if (!pending) throw shellError();
		return await pending;
	},
	/**
	 * Ask the SAME search tab the next related question, folding any new domains
	 * into the same task. Deliberately takes no query argument: native derives
	 * the next variant from the task's own history, so the agent cannot claim
	 * it chose a query the coordinator never ran.
	 */
	researchDiscover: async (taskId: string): Promise<unknown> => {
		const pending = invokeNative<unknown>(
			"octavius_browser_research_discover",
			{ taskId },
		);
		if (!pending) throw shellError();
		return await pending;
	},
	/** Re-read a task's measured progress (never the model's own count). */
	researchStatus: async (taskId: string): Promise<unknown> => {
		const pending = invokeNative<unknown>("octavius_browser_research_status", {
			taskId,
		});
		if (!pending) throw shellError();
		return await pending;
	},
	/** Hand a wall to the human, keeping tab/session/task intact. */
	researchTakeover: async (
		taskId: string,
		reason: string,
		tabId?: string,
	): Promise<unknown> => {
		const pending = invokeNative<unknown>(
			"octavius_browser_research_takeover",
			{
				taskId,
				reason,
				tabId: tabId ?? null,
			},
		);
		if (!pending) throw shellError();
		return await pending;
	},
	/**
	 * Verify a takeover tab and recover it on evidence. The native side
	 * re-perceives the exact tab and classifies the LIVE page: still a wall
	 * (or unreadable) changes nothing, cleared lifts the block and admits the
	 * page. Takes no verdict argument — there is nothing for the agent to
	 * assert here, only a tab to re-check.
	 */
	researchResume: async (taskId: string, tabId?: string): Promise<unknown> => {
		const pending = invokeNative<unknown>("octavius_browser_research_resume", {
			taskId,
			tabId: tabId ?? null,
		});
		if (!pending) throw shellError();
		return await pending;
	},
	/**
	 * Declare (or read) the asset goal for a research task. For requests
	 * that ask for files, yield — not domain coverage — is the terminal
	 * objective. Declaring a goal starts counting; it changes nothing about
	 * how research discovers, scores, budgets or walls.
	 */
	researchFulfill: async (
		taskId: string,
		requestedAssets: number,
	): Promise<unknown> => {
		const pending = invokeNative<unknown>("octavius_browser_research_fulfill", {
			taskId,
			requestedAssets,
		});
		if (!pending) throw shellError();
		return await pending;
	},
	/**
	 * Acquire one ranked research candidate into the Media Library.
	 *
	 * A thin pass-through: the native subsystem owns planning, the human
	 * gate, provider resolution, download, byte validation, hashing,
	 * dedup, provenance and import. This client contributes no acquisition
	 * logic and takes no verdict argument — `requiresHuman` is evidence
	 * the caller states, and native ORs it with its own structural
	 * evidence, so it can only ever make the pipeline MORE careful.
	 */
	researchAcquire: async (args: {
		taskId: string;
		sourceUrl: string;
		directMediaUrl?: string;
		mediaKind: "video" | "image";
		requiresHuman?: boolean;
	}): Promise<unknown> => {
		const pending = invokeNative<unknown>("octavius_browser_research_acquire", {
			taskId: args.taskId,
			sourceUrl: args.sourceUrl,
			directMediaUrl: args.directMediaUrl ?? null,
			mediaKind: args.mediaKind,
			requiresHuman: args.requiresHuman ?? false,
		});
		if (!pending) throw shellError();
		return await pending;
	},

	/**
	 * Perceive the page and return the typed `PageModel`.
	 *
	 * Goes through `octavius_browser_perceive` rather than the generic
	 * `octavius_browser_command` because that command returns a **typed** model.
	 * The untyped path still works and is kept for `search.ts` / `research.ts` /
	 * `media_search.ts`, but a caller asking for a model should get one Rust has
	 * already validated — including the `trust` tag, which the untyped path
	 * silently dropped (D5).
	 */
	perceive: async (options?: {
		level?: PerceptionLevel;
		intent?: PerceptionIntent;
		tabId?: string;
	}): Promise<PageModel> => {
		const pending = invokeNative<WirePageModel>("octavius_browser_perceive", {
			sessionId: "",
			tabId: options?.tabId ?? null,
			level: options?.level ?? 2,
			intent: options?.intent ?? null,
		});
		if (!pending) throw shellError();
		return pageModel(await pending);
	},

	/**
	 * Perform one action through the validated v1.2 path.
	 *
	 * The action is a `BrowserAction` union member rather than a free string, so a
	 * malformed action cannot cross the boundary typed as a valid one. Every
	 * refusal — `STALE_PAGE`, `VERIFY_FAILED`, `CREDENTIAL_FIELD_BLOCKED`, the
	 * chord codes — arrives as an `Error` whose message begins with the code, so a
	 * caller can branch on it rather than string-matching prose.
	 */
	act: async (
		action: BrowserAction,
		payload: Record<string, unknown> = {},
	): Promise<BrowserCommandResult> => {
		const tag = ACTION_PROTOCOL_TAGS[action];
		if (!tag) {
			throw new Error(`UNKNOWN_ACTION: "${action}" is not a browser action.`);
		}
		const pending = invokeNative<{
			observation?: BrowserWireObservation;
			model?: WirePageModel;
			verified?: { verified: boolean; summary: string };
			settle?: { settled: boolean; waitedMs: number; reason: string };
		}>("octavius_browser_act", { command: { type: tag, ...payload } });
		if (!pending) throw shellError();
		const result = await pending;
		return {
			...result,
			observation: result?.observation
				? observation(result.observation)
				: undefined,
			model: result?.model ? pageModel(result.model) : undefined,
		};
	},

	// --- the v1.2 action wrappers ---------------------------------------
	// Thin, typed, and each carrying the ref tuple. They exist so a caller
	// cannot invent a command type string, and so the `pageStateId` requirement
	// is visible at the call site rather than enforced three layers down.

	clickRef: (ref: string, pageStateId: string, authorizationToken?: string) =>
		command({
			type: "input.click",
			ref,
			pageStateId,
			authorizationToken,
		}),
	doubleClick: (
		ref: string,
		pageStateId: string,
		authorizationToken?: string,
	) =>
		command({
			type: "input.doubleClick",
			ref,
			pageStateId,
			authorizationToken,
		}),
	hover: (ref: string, pageStateId: string) =>
		command({ type: "input.hover", ref, pageStateId }),
	selectOption: (
		ref: string,
		pageStateId: string,
		value: string,
		authorizationToken?: string,
	) =>
		command({
			type: "input.select",
			ref,
			pageStateId,
			value,
			authorizationToken,
		}),
	setChecked: (
		ref: string,
		pageStateId: string,
		checked?: boolean,
		authorizationToken?: string,
	) =>
		command({
			type: "input.check",
			ref,
			pageStateId,
			checked,
			authorizationToken,
		}),
	setRadio: (ref: string, pageStateId: string, authorizationToken?: string) =>
		command({
			type: "input.radio",
			ref,
			pageStateId,
			authorizationToken,
		}),
	setSlider: (
		ref: string,
		pageStateId: string,
		value: number,
		authorizationToken?: string,
	) =>
		command({
			type: "input.slider",
			ref,
			pageStateId,
			value,
			authorizationToken,
		}),
	setDate: (
		ref: string,
		pageStateId: string,
		date: { year: number; month: number; day: number },
		authorizationToken?: string,
	) =>
		command({
			type: "input.setDate",
			ref,
			pageStateId,
			...date,
			authorizationToken,
		}),
	keyboard: (spec: string, authorizationToken?: string) =>
		command({ type: "input.keyboard", spec, authorizationToken }),
	/**
	 * Attach a local file.
	 *
	 * The path is validated by `upload_policy::validate_upload` in Rust before the
	 * worker ever sees it, and Rust sets `preValidated` on the command itself. The
	 * editor cannot mint a validated upload — which is the point: the outbound
	 * policy has exactly one implementation and it is not here.
	 */
	upload: (
		ref: string,
		pageStateId: string,
		path: string,
		authorizationToken?: string,
	) =>
		command({
			type: "input.upload",
			ref,
			pageStateId,
			path,
			authorizationToken,
		}),
	drag: (
		sourceRef: string,
		targetRef: string,
		pageStateId: string,
		steps?: number,
		authorizationToken?: string,
	) =>
		command({
			type: "input.drag",
			ref: sourceRef,
			target_ref: targetRef,
			pageStateId,
			steps,
			authorizationToken,
		}),

	/**
	 * The legacy elementId-based click, kept until C30 migrates its four callers.
	 *
	 * Deprecated in favour of {@link BrowserService.clickRef}, which carries the
	 * universal ref tuple. The two are NOT interchangeable — the legacy form can
	 * address an element the model has never been shown, which is the thing §0.B.2
	 * exists to prevent — so they have separate names rather than one overloaded
	 * signature that would let a ref be passed where an id is expected.
	 *
	 * @deprecated Use `clickRef(ref, pageStateId, token?)`.
	 */
	click: (
		elementId: string,
		authorizationToken?: string,
		ref?: { pageStateId: string },
	) =>
		command({
			type: "input.click",
			element_id: elementId,
			authorizationToken,
			ref,
		}),
	type: (
		elementId: string,
		text: string,
		authorizationToken?: string,
		ref?: { pageStateId: string },
	) =>
		command({
			type: "input.type",
			element_id: elementId,
			text,
			authorizationToken,
			ref,
		}),
	press: (key: string) => command({ type: "input.press", key }),
	scroll: (deltaX: number, deltaY: number) =>
		command({ type: "input.scroll", delta_x: deltaX, delta_y: deltaY }),
	/*
	 * Everything below this line is CHROME: a person is driving it.
	 *
	 * The `user` origin is not decoration. Native raises these commands' CDP
	 * admission above agent work for their duration, so a tab switch or an
	 * address-bar navigation is never queued behind a backlog of agent
	 * perceptions. The alternative — ranking by CDP method alone — cannot express
	 * the rule at all, because a user's tab switch and an agent's read are often
	 * literally the same method call.
	 */
	back: () => command({ type: "page.back" }, "user"),
	forward: () => command({ type: "page.forward" }, "user"),
	reload: () => command({ type: "page.reload" }, "user"),
	createTab: (url?: string) => command({ type: "tab.create", url }, "user"),
	listTabs: () => command({ type: "tab.list" }),
	switchTab: (tabId: string) =>
		command({ type: "tab.switch", tab_id: tabId }, "user"),
	closeTab: (tabId: string) =>
		command({ type: "tab.close", tab_id: tabId }, "user"),
	takeControl: () => command({ type: "session.take_control" }, "user"),
	resume: () => command({ type: "session.resume" }, "user"),
	pause: () => command({ type: "session.pause" }, "user"),
	download: (url: string, filename: string, authorizationToken?: string) =>
		command({ type: "download.request", url, filename, authorizationToken }),
	authorize: async (actionType: string, targetId: string): Promise<string> => {
		const pending = invokeNative<string>("octavius_browser_authorize", {
			actionType,
			targetId,
		});
		if (!pending) throw shellError();
		return pending;
	},
	importDownload: (downloadId: string, expectedRevision?: number) => {
		const pending = invokeNative<unknown>("octavius_browser_import_download", {
			downloadId,
			expectedRevision,
		});
		if (!pending) throw shellError();
		return pending;
	},
	addToTimeline: (
		downloadId: string,
		targetTrackId?: string,
		dropTimeMs?: number,
		expectedRevision?: number,
	) => {
		const pending = invokeNative<unknown>("octavius_browser_add_to_timeline", {
			downloadId,
			targetTrackId,
			dropTimeMs,
			expectedRevision,
		});
		if (!pending) throw shellError();
		return pending;
	},
	listen: (handler: (payload: BrowserObservation) => void) =>
		listenNativeEvent<BrowserWireObservation>(
			"octavius://browser-event",
			(payload) => handler(observation(payload)),
		),

	/**
	 * The embedded host's lifecycle: opened, hidden, shown, destroyed.
	 *
	 * `listen` above is the wrong tool for this. An observation only arrives once
	 * something has already driven the browser, and it carries no open/closed
	 * fact — so a panel that had hydrated `running = false` would keep rendering
	 * nothing through the entire first `browser_open`. This stream is what makes
	 * visibility event-driven instead of a one-shot snapshot the panel can go
	 * stale on. It reuses `EmbeddedSession` because native sends the same
	 * `HostSessionInfo` the panel already reads.
	 */
	listenHostState: (handler: (payload: EmbeddedSession) => void) =>
		listenNativeEvent<EmbeddedSession>(
			"octavius://browser-host-state",
			(payload) => handler(payload),
		),

	/**
	 * The outcome of a tab-creation request, on every path.
	 *
	 * A created tab also arrives on the view stream, so this is not needed to
	 * render one — and the panel must keep treating the stream as the only
	 * authority for what exists. It exists for the *failure*: a refused create
	 * used to produce nothing but a rejected promise, which the user cannot tell
	 * from a request still in flight.
	 */
	listenTabEvents: (handler: (payload: TabCreateEvent) => void) =>
		listenNativeEvent<TabCreateEvent>(
			"octavius://browser-tab-event",
			(payload) => handler(payload),
		),

	// --- the embedded browser host ------------------------------------
	// The five commands are the whole native surface of the child WebView2,
	// and their split is the ownership contract made visible at the boundary:
	// React owns layout (it reports a rectangle), native owns lifetime (it
	// creates, positions, hides and destroys the window). A React unmount must
	// call `setEmbeddedVisible(false)` — never the destroy command — so the
	// session survives the panel being closed and reopened.
	ensureEmbedded: async (): Promise<EmbeddedSession> => {
		const pending = invokeNative<EmbeddedSession>(
			"octavius_browser_host_ensure",
		);
		if (!pending) throw shellError();
		return pending;
	},
	setEmbeddedBounds: async (
		x: number,
		y: number,
		width: number,
		height: number,
	): Promise<EmbeddedPlan> => {
		const pending = invokeNative<EmbeddedPlan>(
			"octavius_browser_host_set_bounds",
			{ x, y, width, height },
		);
		if (!pending) throw shellError();
		return pending;
	},
	/**
	 * Place the surface and show it, in one dispatch.
	 *
	 * This replaces the `setEmbeddedBounds` + `setEmbeddedVisible(true)` pair the
	 * surface used to send. Two commands were two moments: the child window could
	 * be shown against the rectangle from before the placement landed, which is
	 * indistinguishable from "the browser is clipped". One command cannot be
	 * observed apart, so the pair is atomic by construction.
	 *
	 * The reply carries both what React measured and where the child window
	 * actually went, so a divergence between the intended layout and the painted
	 * browser is a number rather than a screenshot to interpret.
	 */
	setSurface: async (
		x: number,
		y: number,
		width: number,
		height: number,
		visible: boolean,
	): Promise<EmbeddedSurfacePlacement> => {
		const pending = invokeNative<EmbeddedSurfacePlacement>(
			"octavius_browser_host_set_surface",
			{ x, y, width, height, visible },
		);
		if (!pending) throw shellError();
		return pending;
	},
	setEmbeddedVisible: async (visible: boolean): Promise<boolean> => {
		const pending = invokeNative<boolean>("octavius_browser_host_set_visible", {
			visible,
		});
		if (!pending) throw shellError();
		return pending;
	},
	/**
	 * Measure the browser's placement end to end and report whether it agrees
	 * with the layout.
	 *
	 * Deliberately a separate call from `setSurface` rather than folded into its
	 * reply. `setSurface` answers "what did you apply?" — which is our own
	 * bookkeeping — and this answers "where is the child window, according to
	 * Windows?". Those are different questions, and conflating them is how a
	 * placement bug stayed invisible: a number compared against itself always
	 * agrees.
	 */
	geometryProof: async (
		x: number,
		y: number,
		width: number,
		height: number,
	): Promise<GeometryProof> => {
		const pending = invokeNative<GeometryProof>(
			"octavius_browser_host_geometry_proof",
			{ x, y, width, height },
		);
		if (!pending) throw shellError();
		return pending;
	},
	embeddedSession: async (): Promise<EmbeddedSession> => {
		const pending = invokeNative<EmbeddedSession>(
			"octavius_browser_host_session_info",
		);
		if (!pending) throw shellError();
		return pending;
	},
	/**
	 * Installed WebView2 Runtime version, without creating anything.
	 *
	 * The discriminator for a dead browser: if this answers, the runtime is
	 * present and an environment failure is in our call or our state (move
	 * the profile dir aside); if it fails too, the runtime needs repair.
	 */
	runtimeVersion: async (): Promise<string> => {
		const pending = invokeNative<string>(
			"octavius_browser_host_runtime_version",
		);
		if (!pending) throw shellError();
		return pending;
	},
	/**
	 * Tear the embedded browser down for good: child window, controller,
	 * session.
	 *
	 * An explicit user action only — application shutdown or a "reset this
	 * browser" affordance. It must NEVER be called from a React unmount or
	 * from the surface hook's cleanup: unmount hides (`setEmbeddedVisible`)
	 * precisely so the session survives the panel being closed and reopened.
	 */
	destroyEmbedded: async (): Promise<boolean> => {
		const pending = invokeNative<boolean>("octavius_browser_host_destroy");
		if (!pending) throw shellError();
		return pending;
	},
};
