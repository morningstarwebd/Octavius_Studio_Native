"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
	clearActivity,
	phraseFor,
	pushActivity,
	useActivity,
} from "./activity-feed";
import { browserService, normaliseAddressInput } from "./browser-agent-client";
import { useEmbeddedBrowserSurface } from "./embedded-surface";
import {
	ACTION_GROUPS,
	type ActionGroup,
	filterGroups,
	groupElements,
} from "./grouping";
import {
	acceptHostView,
	applyHostState,
	readinessLabel,
	shouldReportSurface,
} from "./host-state";
import type { HostViewCursor } from "./host-state";
import { ownershipView } from "./ownership";
import { summarizeModel } from "./perception-projection";
import {
	setBrowserWorkspaceOpen,
	useBrowserWorkspaceOpen,
} from "./workspace-visibility";
import type {
	BrowserCommandResult,
	BrowserObservation,
	BrowserStatus,
	PageElement,
	PageEntity,
	PageModel,
	PerceptionIntent,
} from "./types";

/** How many elements the panel shows before it says so. */
const MAX_SHOWN = 60;

/**
 * Agent X Browser — floating Octavius-owned browser workspace.
 *
 * The real webpage renders in the embedded child WebView2 (the same session
 * Agent X drives over CDP), positioned over the surface below by the native
 * host. This shell is the Octavius chrome around it: tabs, address, takeover
 * controls, and the structured model Agent X acts on.
 *
 * **It never renders screenshots or a fake DOM.** The panel below is the same
 * structured model Agent X acts on — the same refs, the same entity grouping, the
 * same diff. Showing a picture of the page would be a *different* thing from
 * showing what the agent sees, and a user comparing the two would be comparing
 * two different sources of truth.
 */
export function BrowserAgentWindow() {
	const [status, setStatus] = useState<BrowserStatus | null>(null);
	const [model, setModel] = useState<PageModel | null>(null);
	const [tabs, setTabs] = useState<
		{ id: string; title: string; url: string }[]
	>([]);
	const [address, setAddress] = useState("");
	const addressRef = useRef<HTMLInputElement | null>(null);
	/**
	 * The authoritative browser view, straight from the host-state stream:
	 * tabs, active tab, URL and title with a sequence number. Tabs, the
	 * address bar and the active tab render from here — never by waiting for
	 * a full PageModel to learn where the browser is.
	 */
	const [view, setView] = useState<{
		tabs: {
			id: string;
			createdSeq: number;
			title: string | null;
			url: string | null;
			/** Native's label for the strip. Never an id. */
			displayTitle: string | null;
			state?: "new" | "loading" | "ready" | "error";
		}[];
		activeTabId: string | null;
		url: string | null;
		title: string | null;
		/** First-open stage from the host stream. Gates the "starting" state. */
		readiness: import("./browser-agent-client").BrowserReadiness | null;
		/** A sensitive browser request is waiting for the human (Phase 5/6). */
		waitingForUser: boolean;
	} | null>(null);
	/** What the panel has already rendered — older snapshots are dropped. */
	const lastView = useRef<HostViewCursor | null>(null);
	const [typeText, setTypeText] = useState("");
	const [selectedRef, setSelectedRef] = useState("");
	// The panel's own refresh intent. Fixed: the user expresses intent through
	// Agent X; the panel never picks the capability. Agent X's own perceive
	// calls carry their own intent through the tool — this state only feeds
	// the manual refresh below.
	const [intent] = useState<PerceptionIntent>("generic");
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);
	/**
	 * The agent's current activity, read from the existing feed.
	 *
	 * The browser window used to render none of this: it showed the page and the
	 * ownership dot, and nothing else. Agent X then spent whole seconds — a
	 * perception is ~1.4MB of CDP, a scan batch is several of them, a model turn
	 * is longer — with the chrome completely still. A still browser under a still
	 * cursor is indistinguishable from a hung one, which is how "the browser
	 * hangs" got reported for what was actually a quiet CDP round trip. One line
	 * of prose costs nothing and removes the ambiguity.
	 */
	const activity = useActivity();
	/** What the strip shows: the newest thing the agent said it was doing. */
	const latestActivity = activity.length > 0 ? activity[activity.length - 1] : null;
	const [minimized, setMinimized] = useState(false);
	/**
	 * Open/closed intent, shared with the navbar's **Window** menu.
	 *
	 * This is the manual path in: a person asks for a browser, and the browser
	 * appears. It used to be local state, which meant the ONLY way to open the
	 * browser was Agent X calling `browser_open` — the panel was unreachable
	 * until the agent had used it once. A store is what lets the menu express the
	 * same intent from another subtree; see `workspace-visibility.ts`.
	 */
	const workspaceOpen = useBrowserWorkspaceOpen();
	/** `null` until the first action reports one. */
	const [cursor, setCursor] = useState<"os" | "cdp-fallback" | null>(null);
	/**
	 * The PageModel inspector, closed by default.
	 *
	 * The page is what the user came to look at. The structured model is the
	 * agent's view of the page — useful, but a debugging surface, so it is one
	 * click away rather than occupying the majority of the window by default.
	 */
	const [showInspector, setShowInspector] = useState(false);
	const booted = useRef(false);
	/**
	 * The rectangle native paints the embedded browser into. React only ever
	 * reports this element's geometry (see `embedded-surface.ts`); the child
	 * `WS_CHILD` window, its session, and its lifetime are all native-owned.
	 * Reporting is active exactly while this panel is on screen — which means
	 * `status?.running` is part of it. Without that term the hook's effect ran
	 * once while the surface element did not exist yet (`surfaceRef.current` was
	 * `null`), its deps never changed, and the browser was never told where to
	 * paint even after the panel appeared. Unmounting still hides; it never
	 * destroys.
	 */
	const surfaceRef = useRef<HTMLDivElement | null>(null);
	const { session: embeddedSession, error: embeddedError, geometry } =
		useEmbeddedBrowserSurface(
			surfaceRef,
shouldReportSurface({
			running: Boolean(status?.running),
			hidden: !workspaceOpen,
			minimized,
		}),
	);

	const perceive = useCallback(
		async (nextIntent: PerceptionIntent = intent) => {
			const next = await browserService.perceive({
				level: 2,
				intent: nextIntent,
			});
			setModel(next);
			setAddress(next.page.url);
			return next;
		},
		[intent],
	);

	useEffect(() => {
		if (booted.current) return;
		booted.current = true;
		void browserService
			.status()
			.then(async (s) => {
				setStatus(s);
				if (s.observation) setAddress(s.observation.url);
				// Deliberately NO mount-time perception. A full Level-2 model is
				// a ~600KB AX tree plus an ~800KB DOM on the one WebView2 UI
				// thread, and the shell collecting one on every mount/reconnect
				// is how it used to compete with the agent it is meant to
				// frame. Agent X owns perception; the chrome hydrates from the
				// host-state view stream below, and the page arrives through
				// the normal page stream or the user's own refresh.
			})
			.catch(() => undefined);
		const unlisten = browserService.listen(
			(observation: BrowserObservation) => {
				setStatus((current) =>
					current ? { ...current, observation } : current,
				);
				setAddress(observation.url);
			},
		);
		const unlistenHost = browserService.listenHostState((host) => {
			// Stale snapshots are dropped, never rendered: an older view
			// arriving after a newer one would resurrect a dead URL or tab set.
			const cursor = acceptHostView(host, lastView.current);
			if (!cursor) return;
			lastView.current = cursor;
			// The panel learns that the browser exists from the host, not from a
			// snapshot it happened to take. `status()` on mount still hydrates,
			// so a reconnect or a hot reload reattaches correctly — but this
			// stream is what makes an agent-triggered `browser_open` visible
			// instead of leaving the panel rendering nothing for the rest of
			// the session.
			setStatus((current) => applyHostState(current, host));
			setView({
				tabs: (host.tabs ?? []).map((tab) => ({
					id: tab.id,
					createdSeq: tab.createdSeq,
					title: tab.title ?? null,
					url: tab.url ?? null,
					displayTitle: tab.displayTitle ?? null,
					state: tab.state,
				})),
				activeTabId: host.activeTabId ?? null,
				url: host.url ?? null,
				title: host.title ?? null,
				readiness: host.readiness ?? null,
				waitingForUser: host.waitingForUser === true,
			});
			if (host.live) {
				// An agent opening the browser is an explicit request to see it,
				// so a previously closed workspace comes back rather than leaving
				// the user with a live browser and no window onto it.
				setBrowserWorkspaceOpen(true);
				// Never clobber an address the user is typing: the stream wins
				// everywhere except the focused field.
				if (host.url && document.activeElement !== addressRef.current) {
					setAddress(host.url);
				}
				// Deliberately NO perception here. This event says the browser
				// exists; it says nothing about what is on the page. Collecting a
				// PageModel is a ~600KB AX tree plus an ~800KB DOM, and Agent X
				// owns perception — so the UI asking for one on every open means
				// the shell competes with the agent for the same UI thread and CDP
				// queue. A lifecycle event that triggers the expensive work it is
				// meant to announce is how the editor froze. The panel renders its
				// chrome and its "starting" state; the page arrives through the
				// normal page stream or the user's own refresh.
			}
		});
		const unlistenTab = browserService.listenTabEvents((event) => {
			// The panel renders tabs from the view stream and NEVER from this
			// event — a created tab is already on its way. What this stream is for
			// is the failure: a refused create used to be silent, and silence is
			// indistinguishable from "still working".
			if (event.kind !== "create_failed") return;
			setError("Could not open a new tab. Try again.");
			// Prose, not the native code: `HOST_ENV_FAILED: the embedded browser
			// is not running` is a runtime state, not something a person can act on.
			void event.error;
		});
		return () => {
			unlisten?.();
			unlistenHost?.();
			unlistenTab?.();
		};
		// `perceive` is stable for the life of the intent; re-running this on every
		// intent change would re-perceive in a loop.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, []);

	const run = useCallback(
		async (
			message: string,
			operation: () => Promise<BrowserCommandResult | unknown>,
		) => {
			setBusy(true);
			setError(null);
			if (message) pushActivity("user", message);
			try {
				const result = (await operation()) as BrowserCommandResult;
				if (result && typeof result === "object") {
					if ("observation" in result && result.observation) {
						setStatus((current) =>
							current
								? {
										...current,
										observation: result.observation as BrowserObservation,
									}
								: current,
						);
					}
					if (result.model) setModel(result.model);
					// The cursor verdict is a §5.7 diagnostic. Surfaced only when it
					// is NOT the happy path, so a persistent badge means a guard is
					// genuinely failing rather than being decoration.
					const verdict = (result as { result?: { cursor?: string } }).result
						?.cursor;
					if (verdict === "os" || verdict === "cdp-fallback")
						setCursor(verdict);
					const download = result.download;
					if (download?.id) {
						pushActivity(
							"system",
							`Download ${download.status ?? "requested"}: ${download.filename ?? download.id}`,
						);
					}
				}
				const nextTabs = (
					result as { tabs?: { id: string; title: string; url: string }[] }
				)?.tabs;
				if (Array.isArray(nextTabs)) setTabs(nextTabs);
			} catch (reason) {
				const message =
					reason instanceof Error ? reason.message : String(reason);
				setError(message);
				// The code is kept separate from the prose so the feed shows what
				// happened, and `setError` shows what to do about it.
				const code = message.split(":")[0]?.trim() ?? "";
				pushActivity(
					"system",
					code ? `${code} — action refused` : "Action refused",
				);
			} finally {
				setBusy(false);
			}
		},
		[],
	);

	const observation = status?.observation;
	const ownership = ownershipView(model, observation?.owner);
	// The view stream is authoritative for chrome: tabs, active tab and URL come
	// from the host snapshot, not from waiting on a perception.
	//
	// The label is `displayTitle` and it is ALWAYS present. `tabs` (from a
	// `browser_list_tabs` result) can carry a fresher probed title, so it wins
	// when it has one — but a tab id is never a fallback. Before native owned the
	// fallback, every inactive tab arrived with `title: null` (the view stream
	// probes only the active tab, by design) and this chain ended at `tab.id`,
	// which is how the strip filled with `tab-1`, `tab-2`.
	const titledById = new Map(tabs.map((tab) => [tab.id, tab]));
	const viewTabs = (view?.tabs ?? []).map((tab) => ({
		id: tab.id,
		title:
			titledById.get(tab.id)?.title || tab.displayTitle || tab.title || "",
		url: titledById.get(tab.id)?.url || tab.url || "",
		state: tab.state,
	}));
	const activeTabId =
		view?.activeTabId ?? model?.tab.id ?? observation?.activeTabId ?? "";
	const shownTabs =
		viewTabs.length > 0
			? viewTabs
			: tabs.length > 0
				? tabs
				: activeTabId
					? [
							{
								id: activeTabId,
								title: observation?.title ?? "New Tab",
								url: observation?.url ?? "",
							},
						]
					: [];

	// What the panel filters by is DERIVED from agent-owned state, never picked
	// by the user: an auth wall narrows to the auth groups, everything else
	// shows the generic slice. The locked rule is "the user expresses intent;
	// Agent X chooses the internal capability" — a "What the agent is doing"
	// picker inverts it, so there is no picker. The read-only status line
	// below reports; it never decides.
	const viewIntent: PerceptionIntent =
		ownership.state === "auth_required" ||
		ownership.state === "captcha_required"
			? "auth"
			: "generic";

	// Group, filter by the derived intent, then cap — the same three steps the
	// worker runs, in the same order. `grouping.ts` explains why this is a
	// mirrored copy and which test proves the two agree.
	const grouped = useMemo(() => {
		if (!model) return null;
		return filterGroups(groupElements(model.interactive, 40), viewIntent);
	}, [model, viewIntent]);

	// A hide that preserved the session would be a lie if it called `close()`.
	// §78: hide ≠ cancel. The session, its tabs and its page state all survive.
	//
	// Two things happen, and they are separate on purpose:
	//   - the input half pauses, so a mid-task hide cannot orphan a run;
	//   - the native child is told to hide, so the page stops painting over the
	//     editor while nothing is showing it.
	// Neither destroys anything. Only an explicit reset does that.
	const hide = () => {
		void browserService.pause().catch(() => undefined);
		void browserService.setEmbeddedVisible(false).catch(() => undefined);
		pushActivity(
			"system",
			"Panel hidden — the browser session is still running",
		);
		setBrowserWorkspaceOpen(false);
	};

	// Escape reopens the workspace from the collapsed pill. Bound to the INTENT,
	// not to a local flag, so the navbar menu's checkbox and this key agree.
	useEffect(() => {
		if (workspaceOpen) return;
		const onKey = (event: KeyboardEvent) => {
			if (event.key === "Escape") setBrowserWorkspaceOpen(true);
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [workspaceOpen]);

	// THE MANUAL PATH. This is a hook, so it must run on every render — it
	// lives ABOVE the conditional returns below. If it were after them, closing
	// the workspace would skip it while opening would add it, and React would
	// throw "Rendered more hooks than during the previous render".
	//
	// Opening the browser is `BrowserHost::ensure` and nothing else: create the
	// WebView2 environment, the `WS_CHILD` window and the controller, then land on
	// the search engine. There is no model call, no agent run and no research task
	// anywhere in it, which is the whole point — a person can browse without ever
	// opening the AI panel.
	//
	// Guarded by `running` so it cannot fight the host for the same creation, and
	// best-effort so a failure surfaces as the readiness stage rather than an
	// unhandled rejection. `ensure` is idempotent, so a re-open after a hide costs
	// nothing and returns the SAME session.
	useEffect(() => {
		if (!workspaceOpen || minimized || status?.running) return;
		let cancelled = false;
		void browserService
			.ensureEmbedded()
			.then(() => {
				if (cancelled) return;
				pushActivity("system", "Browser opened");
			})
			.catch((error) => {
				if (cancelled) return;
				setError(
					error instanceof Error
						? `Could not start the browser: ${error.message}`
						: String(error),
				);
			});
		return () => {
			cancelled = true;
		};
	}, [workspaceOpen, minimized, status?.running]);

	// CLOSED, by the user's own hand (the Window menu or the Hide button).
	//
	// Two sub-cases, and the difference matters. With no native session there is
	// nothing to show and nothing to say — `null`. With a live session the
	// browser is still running (hide is not cancel, not destroy), so a restore
	// affordance is honest and useful. Both are reachable without Agent X.
	if (!workspaceOpen) {
		if (!status?.running) return null;
		return (
			<button
				type="button"
				onClick={() => setBrowserWorkspaceOpen(true)}
				className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-white/15 bg-[#1c1b22]/95 px-4 py-2 text-xs text-white/80 shadow-2xl"
				aria-label="Show the browser workspace"
			>
				Browser — session still running · show
			</button>
		);
	}

	// A browser that is starting must still RENDER its chrome. Returning `null`
	// here is what made the whole thing feel broken: the user asked for a
	// browser, React decided it did not exist yet, and the screen showed nothing
	// at all while native was busy creating it. The readiness machine
	// (`readinessLabel`) already knows the honest stages — "Starting the
	// browser…", "Browser is up — placing the page…" — so the panel shows one of
	// those instead of vanishing.
	//
	// React renders the CHROME. It never renders the page. The page is the native
	// child window, and the surface element below is an empty rectangle that
	// native paints into.
	const starting = !status?.running;
	const readinessText = starting
		? "Starting the browser…"
		: readinessLabel({ live: true, readiness: view?.readiness ?? null });

	if (minimized) {
		return (
			<button
				type="button"
				onClick={() => setMinimized(false)}
				className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-white/15 bg-[#1c1b22]/95 px-4 py-2 text-xs text-white/80 shadow-2xl"
				aria-label="Restore Agent X browser"
			>
				Agent X Browser —{" "}
				{model?.page.title || observation?.title || view?.title || "ready"} ·
				restore
			</button>
		);
	}

	return (
		<section
			aria-label="Agent X browser workspace"
			className="fixed inset-x-3 top-14 bottom-24 z-50 flex flex-col overflow-hidden rounded-2xl border border-white/15 bg-[#17161c]/97 shadow-2xl md:left-16 xl:right-[390px]"
		>
			<header className="flex items-center gap-2 border-b border-white/10 bg-[#211f29] px-3 py-2">
				<span className="text-sm">🌐</span>
				<div className="min-w-0">
					<div className="truncate text-xs font-semibold text-white">
						Agent X Browser
					</div>
					{/* Ownership is rendered from the machine, never from a button
					    state. See ownership.ts for what that prevents. */}
					<div className="flex items-center gap-1.5 text-[10px] text-white/50">
						<span
							data-testid="ownership-state"
							data-state={ownership.state}
							className="rounded bg-white/10 px-1.5 py-0.5 text-white/70"
						>
							{ownership.label}
						</span>
						{model?.page.loading ? <span>loading…</span> : null}
						{/* Phase 19: the engine is WebView2/Edge, not a Chromium the user owns.
					    The user does not care which engine is embedded, and naming the
					    wrong one was a false claim. */}
					<span>Octavius Browser</span>
						{cursor === "cdp-fallback" ? (
							<span
								data-testid="cursor-badge"
								className="rounded bg-amber-300/20 px-1.5 py-0.5 text-amber-200"
								title="A cursor guard is failing, so the agent is clicking without moving the real pointer."
							>
								pointer hidden
							</span>
						) : cursor === "os" ? (
							<span className="rounded bg-emerald-300/15 px-1.5 py-0.5 text-emerald-200">
								pointer visible
							</span>
						) : null}
					</div>
				</div>
				<div className="ml-auto flex items-center gap-1">
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={() =>
							void run("Focusing the browser window", () =>
								browserService.bringToFront(),
							)
						}
						aria-label="Focus browser window"
					>
						⤢
					</button>
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={() =>
							void run("Minimizing", () => browserService.minimize())
						}
						aria-label="Minimize browser window"
					>
						−
					</button>
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={() => {
						setMinimized(true);
						void browserService
							.setEmbeddedVisible(false)
							.catch(() => undefined);
					}}
						aria-label="Collapse the workspace panel"
					>
						▾
					</button>
					{/* Hide, not Close. `close()` tears the browser down and loses the
					    session, its tabs and its page state; §78 requires hide ≠ cancel. */}
					<button
						type="button"
						data-testid="hide-panel"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={hide}
					>
						Hide
					</button>
				</div>
			</header>

			<div
				className="flex items-center gap-1 overflow-x-auto border-b border-white/10 bg-[#1b1a21] px-2 py-1.5"
				role="tablist"
				aria-label="Browser tabs"
			>
				{shownTabs.map((tab) => (
					<button
						key={tab.id}
						role="tab"
						aria-selected={activeTabId === tab.id}
						type="button"
						// Browser chrome stays usable while the agent works: tab
						// switching is a view operation, not an agent action, so it
						// is never gated on `busy`. The URL follows through the
						// host-state view stream — no full perception required.
						onClick={() =>
							void run(`Switched to ${tab.title || tab.id}`, async () => {
								const result = await browserService.switchTab(tab.id);
								return result;
							})
						}
						title={tab.url}
						className={`max-w-44 truncate rounded-md px-2 py-1 text-[11px] ${
							activeTabId === tab.id
								? "bg-white/15 text-white"
								: "text-white/55 hover:bg-white/10"
						}`}
					>
						{tab.title || tab.id}
					</button>
				))}
				<button
					type="button"
					onClick={() =>
						void run("Opening a tab", () => browserService.createTab())
					}
					className="rounded-md px-2 py-1 text-[11px] text-white/55 hover:bg-white/10"
					aria-label="New tab"
				>
					+
				</button>
			</div>

			<div className="flex items-center gap-1 border-b border-white/10 p-2">
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs text-white/80"
					onClick={() => void run("Going back", () => browserService.back())}
					aria-label="Back"
				>
					←
				</button>
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs text-white/80"
					onClick={() =>
						void run("Going forward", () => browserService.forward())
					}
					aria-label="Forward"
				>
					→
				</button>
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs text-white/80"
					onClick={() => void run("Reloading", () => browserService.reload())}
					aria-label="Reload"
				>
					↻
				</button>
				<input
					ref={addressRef}
					value={address}
					onChange={(e) => setAddress(e.target.value)}
					onKeyDown={(e) => {
						if (e.key === "Enter") {
							// The address follows through the view stream after the
							// navigation commits; blocking the op on a full
							// perception would make the address bar feel frozen.
							void run("Navigating", async () => {
								// `user`: someone typed this and pressed Enter. It is
								// admitted ahead of agent CDP work, and the URL that
								// comes back through the view stream becomes the new
								// address — no perception needed to update the bar.
								//
								// Normalised first. A person typing `duckduckgo` means
								// "go to DuckDuckGo", and the fence requires an
								// authority component — so without this the most ordinary
								// thing anyone does in an address bar is refused as
								// `NAVIGATION_BLOCKED`. The fence stays strict; the
								// human edge adapts to it.
								const target = normaliseAddressInput(address);
								if (!target) {
									throw new Error("Enter a web address to open.");
								}
								const result = await browserService.navigate(
									target,
									"user",
								);
								return result;
							});
						}
					}}
					className="min-w-0 flex-1 rounded-md bg-black/30 px-2 py-1.5 font-mono text-[11px] text-white/85 outline-none ring-1 ring-white/10"
					aria-label="Browser address"
					spellCheck={false}
				/>
			</div>

			{/* The auth banner distinguishes the two walls. A CAPTCHA behind a
			    "sign in" message sends the user looking for a form that is not there. */}
			{ownership.state === "auth_required" ||
			ownership.state === "captcha_required" ? (
				<div
					data-testid="auth-banner"
					className="border-b border-amber-300/20 bg-amber-300/10 px-3 py-2 text-[11px] text-amber-200"
				>
					{ownership.hint}
				</div>
			) : view?.waitingForUser ? (
				// A sensitive browser request (camera, microphone, geolocation, …) the
				// agent cannot answer. The exact same tab is offered to the human —
				// no second browser, no session transfer, no cookie copying.
				<div
					data-testid="permission-banner"
					className="border-b border-sky-300/20 bg-sky-300/10 px-3 py-2 text-[11px] text-sky-100"
				>
					This site needs your attention — the agent cannot answer permission
					prompts. Take control to respond, then Resume Agent.
				</div>
			) : null}

			<div className="flex items-center gap-2 border-b border-white/10 px-3 py-1.5 text-[11px]">
				<span className="truncate text-white/60">
					{model?.page.title || observation?.title || view?.title || "New tab"}
				</span>
				{model ? (
					<span
						aria-label="What the agent is doing"
						className="rounded bg-white/5 px-1.5 py-0.5 text-[10px] text-white/60"
					>
						{ownership.label}
					</span>
				) : null}
				{ownership.action === "resume" ? (
					<button
						type="button"
						className="ml-auto rounded border border-[#b9a3ff]/40 px-2 py-1 text-[#cabdff]"
						onClick={() =>
							void run("Handing control back to the agent", async () => {
								const result = await browserService.resume();
								await perceive().catch(() => undefined);
								return result;
							})
						}
						disabled={busy}
					>
						Resume Agent
					</button>
				) : (
					<button
						type="button"
						className="ml-auto rounded border border-white/10 px-2 py-1 text-white/70"
						onClick={() =>
							void run("Taking control — agent input paused", () =>
								browserService.takeControl(),
							)
						}
						disabled={busy}
					>
						Take Control
					</button>
				)}
			</div>

			{/*
			 * The embedded browser surface. Native paints the child WebView2 into
			 * exactly this rectangle; React only reports its geometry (see
			 * `embedded-surface.ts`). When the host is live the placeholder below is
			 * covered by the real page — it is what a screenshot-less web preview,
			 * a test renderer, or a shell without the host sees instead.
			 */}
			<div
				ref={surfaceRef}
				data-testid="embedded-browser-surface"
				aria-label="Live browser page"
				// The page IS the browser. It takes every pixel the chrome and the
				// status strip don't need, and grows to fill whatever is left when
				// the inspector is closed — rather than a fixed minority share with
				// a data table underneath it.
				className="min-h-0 flex-1 bg-black"
			>
{embeddedSession?.live ? null : (
				<div className="flex h-full flex-col items-center justify-center gap-1 px-4 text-center">
					<div className="text-[11px] text-white/55">
						{// Not a stand-in for the page. This rectangle is empty *because the native
						// page is being placed into it* — React never renders the web page, so the
						// honest thing here is a stage name, not a fake of one.
						readinessText ?? "Preparing…"}
					</div>
					<div className="max-w-full truncate font-mono text-[10px] text-white/35">
						{embeddedError ?? (embeddedSession ? "" : "…")}
					</div>
				</div>
			)}
			</div>

			{/*
			 * The status strip, and — only when asked — the structured inspector.
			 *
			 * Note what is NOT here: React controls are never placed over the
			 * native child HWND above. It is a real OS window, not a DOM node, so
			 * anything drawn on top of it would sit *behind* it. Chrome above,
			 * status below, page between: the composition that actually works on
			 * Windows, and the reason the viewport can be one clean rectangle.
			 */}
			{showInspector ? (
				<div className="flex min-h-0 max-h-[45%] shrink-0">
					<div className="flex min-w-0 flex-1 flex-col bg-[#f6f6f7] text-[#1c1c22]">
						<div className="border-b border-black/10 px-3 py-1.5 text-[10px] uppercase tracking-wide text-black/45">
							Page model · the agent&apos;s view · untrusted web content
						</div>
						<div className="min-h-0 flex-1 overflow-auto px-3 py-2">
							{model ? (
								<div className="space-y-3">
									<div className="text-sm font-semibold">
										{model.page.title || "(untitled page)"}
									</div>
									<div className="text-[11px] text-black/50">
										{summarizeModel(model)}
									</div>
									<DiffStrip model={model} />
									<EntityList
										entities={model.entities}
										elements={model.interactive}
									/>
									<GroupedElements
										groups={
											grouped?.groups ??
											({} as Record<ActionGroup, PageElement[]>)
										}
										dropped={grouped?.dropped ?? {}}
										truncated={grouped?.truncated === true}
										selectedRef={selectedRef}
										onSelect={setSelectedRef}
										canAct={ownership.mayAct}
										busy={busy}
										pageStateId={model.page.stateId}
										onAct={(element) =>
											void run(`Clicking ${element.name || element.ref}`, () =>
												browserService.clickRef(
													element.ref,
													model.page.stateId,
												),
											)
										}
									/>
								</div>
							) : (
								<div className="text-xs text-black/40">
									No page model yet. Press Read to ask the agent what it can
									see.
								</div>
							)}
						</div>
						<div className="flex items-center gap-1 border-t border-black/10 p-2">
							<span className="font-mono text-[10px] text-black/45">
								{selectedRef || "select an element"}
							</span>
							<input
								value={typeText}
								onChange={(e) => setTypeText(e.target.value)}
								placeholder={
									selectedRef
										? `Type into ${selectedRef}…`
										: "Select an element first"
								}
								className="min-w-0 flex-1 rounded-md border border-black/15 bg-white px-2 py-1.5 text-xs outline-none"
								aria-label="Type into selected element"
							/>
							<button
								type="button"
								disabled={busy || !ownership.mayAct || !selectedRef || !model}
								onClick={() =>
									void run("Typing into the selected field", async () => {
										if (!model) return {};
										return browserService.act("type", {
											ref: selectedRef,
											text: typeText,
											pageStateId: model.page.stateId,
										});
									})
								}
								className="rounded-md bg-black px-3 py-1.5 text-xs text-white disabled:opacity-30"
							>
								Type
							</button>
						</div>
					</div>
				</div>
			) : null}

			{/*
			 * Status strip: ownership, the agent's current activity, the page, and
			 * one click to the structured model. Deliberately a strip and not a
			 * pane — the reasoning and the full feed already live in the Agent X
			 * panel beside the editor, and duplicating them here is what made the
			 * workspace read as an agent console with a browser attached.
			 *
			 * The activity line is the reason the browser never reads as hung.
			 * Agent X spends real seconds between visible actions: a CDP
			 * perception is ~1.4MB, a scan batch is several collections, a model
			 * turn is longer still. During every one of those the chrome sits
			 * still, and a still browser under a still cursor is indistinguishable
			 * from a dead one. Naming what it is doing costs one line and turns
			 * "frozen" into "working".
			 */}
			<div className="flex shrink-0 items-center gap-2 border-t border-white/10 bg-[#211f29] px-3 py-1.5 text-[11px] text-white/55">
				<span
					data-testid="status-ownership"
					className="flex shrink-0 items-center gap-1"
				>
					<span
						className={
							ownership.state === "agent"
								? "h-1.5 w-1.5 rounded-full bg-emerald-400"
								: "h-1.5 w-1.5 rounded-full bg-amber-300"
						}
					/>
					{ownership.label}
				</span>
				{/*
				 * The agent's current activity, when there is one. Read from the
				 * existing activity feed rather than from a second subscription, so
				 * there is exactly one place that knows what Agent X is doing.
				 */}
				{busy || latestActivity ? (
					<span
						data-testid="agent-activity"
						className="flex shrink-0 items-center gap-1 text-white/45"
					>
						{busy ? (
							<span
								aria-hidden
								className="h-1.5 w-1.5 animate-pulse rounded-full bg-sky-400"
							/>
						) : null}
						<span className="max-w-56 truncate">
							{busy ? "Agent working…" : latestActivity?.message}
						</span>
					</span>
				) : null}
				{model?.page.loading || embeddedSession || view ? (
					<span className="truncate text-white/35">
						{model || observation
							? address || embeddedSession?.title || "…"
							: // The readiness stage, not a bare spinner. Only
								// `interactive` clears this; a browser stuck at an
								// earlier stage names where it stopped instead of
								// saying nothing while the user waits.
								(readinessLabel({
										live: true,
										readiness: view?.readiness ?? null,
									}) ??
									"Waiting for Agent X — the page arrives with its first perception…")}
					</span>
				) : null}
				{/*
				 * The geometry proof, rendered.
				 *
				 * The "browser is clipped" argument was being had from
				 * screenshots, which cannot distinguish a CSS fault from a
				 * coordinate-transform fault from a window-placement fault. This
				 * line is the arithmetic: where the layout said the page goes,
				 * where native placed it, where Windows says the child window
				 * actually is, and the delta between the last two.
				 *
				 * `withinTolerance=true` next to a visibly clipped page is a real
				 * result — it exonerates geometry and points at input routing or
				 * paint order instead. Without it visible, that conclusion cannot
				 * be reached during a live session.
				 */}
				{geometry ? (
					<span
						data-testid="browser-geometry"
						className="truncate font-mono text-[10px] text-white/30"
						title={geometry}
					>
						{geometry}
					</span>
				) : null}
				<button
					type="button"
					onClick={() => setShowInspector((open) => !open)}
					className="ml-auto shrink-0 rounded border border-white/10 px-2 py-0.5 text-[10px] text-white/60 hover:text-white"
					aria-pressed={showInspector}
				>
					{showInspector ? "Hide page model" : "Page model"}
				</button>
			</div>

			{error ? (
				<div className="shrink-0 border-t border-red-400/20 bg-red-500/10 px-3 py-1.5 text-[11px] text-red-200">
					{error}
				</div>
			) : null}
		</section>
	);
}

/**
 * The diff strip.
 *
 * Omitted entirely when there is nothing to say. A line that always reads
 * "unchanged" is a line the eye skips — and then it also skips the turn it
 * changes.
 */
function DiffStrip({ model }: { model: PageModel }) {
	const diff = model.diff;
	if (!diff) return null;
	if (diff.navigation) {
		return (
			<div
				data-testid="diff-strip"
				className="rounded bg-black/5 px-2 py-1 text-[11px] text-black/60"
			>
				The page navigated.
			</div>
		);
	}
	const parts: string[] = [];
	if (diff.added.length) parts.push(`+${diff.added.length} new`);
	if (diff.removed.length) parts.push(`−${diff.removed.length} gone`);
	if (diff.entitiesAdded.length)
		parts.push(`+${diff.entitiesAdded.length} results`);
	// Resolved against the CURRENT model, not the previous one: a changed ref may
	// have been renamed, and printing the old name would describe a control that
	// no longer exists.
	const byRef = new Map(model.interactive.map((e) => [e.ref, e]));
	for (const change of diff.changed.slice(0, 3)) {
		const element = byRef.get(change.ref);
		parts.push(`${element?.name ?? change.ref} ${change.fields.join("/")}`);
	}
	if (!parts.length) return null;
	return (
		<div
			data-testid="diff-strip"
			className="rounded bg-black/5 px-2 py-1 text-[11px] text-black/60"
		>
			Changed: {parts.join(" · ")}
		</div>
	);
}

/**
 * The detected results, each showing the refs it owns.
 *
 * This is the piece that makes "the third result's Download button" legible to a
 * person. Without it, forty Download buttons in a flat list are forty identical
 * rows and the human cannot tell which one the agent is about to press.
 */
function EntityList({
	entities,
	elements,
}: {
	entities: PageEntity[];
	elements: PageElement[];
}) {
	if (!entities.length) return null;
	const byOrdinal = new Map(elements.map((e) => [e.ordinal, e]));
	return (
		<div className="space-y-1" data-testid="entity-list">
			{entities.slice(0, 12).map((entity) => (
				<div
					key={entity.id}
					className="rounded border border-black/10 bg-white px-2 py-1.5"
				>
					<div className="flex items-center gap-2 text-[11px]">
						<span className="rounded bg-black/5 px-1 font-mono text-[10px] text-black/50">
							#{entity.ordinal}
						</span>
						<span className="min-w-0 flex-1 truncate font-medium">
							{entity.label ?? "(unlabelled result)"}
						</span>
					</div>
					{Object.entries(entity.refs).length ? (
						<div className="mt-1 flex flex-wrap gap-1">
							{Object.entries(entity.refs).map(([kind, ref]) => (
								<span
									key={`${entity.id}-${kind}`}
									className="rounded bg-black/5 px-1 font-mono text-[10px] text-black/50"
									title={`${kind} control of result ${entity.ordinal}`}
								>
									{kind}: {ref}
								</span>
							))}
						</div>
					) : null}
					{/* The child elements, so a human can see which control on the
					    card each ref actually is. */}
					<div className="mt-1 flex flex-wrap gap-1 text-[10px] text-black/40">
						{elements
							.filter(
								(e) => e.ordinal === entity.ordinal && e.role !== "listitem",
							)
							.map((e) => (
								<span key={e.ref}>
									{e.ref} {e.role}
									{byOrdinal.get(e.ordinal) ? "" : ""}
								</span>
							))}
					</div>
				</div>
			))}
			{entities.length > 12 ? (
				<div className="text-[10px] text-black/40">
					+{entities.length - 12} more results
				</div>
			) : null}
		</div>
	);
}

/** The action groups, in the order a person is most likely working through them. */
const GROUP_ORDER = ACTION_GROUPS;

function GroupedElements({
	groups,
	truncated,
	dropped,
	selectedRef,
	onSelect,
	canAct,
	busy,
	onAct,
}: {
	groups: Record<ActionGroup, PageElement[]>;
	truncated: boolean;
	dropped: Record<string, number>;
	selectedRef: string;
	onSelect: (ref: string) => void;
	canAct: boolean;
	busy: boolean;
	pageStateId: string;
	onAct: (element: PageElement) => void;
}) {
	const shown = GROUP_ORDER.flatMap((name) =>
		(groups?.[name] ?? []).slice(0, MAX_SHOWN),
	);
	if (!shown.length) {
		return (
			<div className="text-xs text-black/40">
				No actionable elements on this page.
			</div>
		);
	}
	return (
		<div className="space-y-2">
			{GROUP_ORDER.map((name) => {
				const items = groups?.[name];
				if (!items?.length) return null;
				return (
					<div key={name} data-testid={`group-${name}`}>
						<div className="mb-1 text-[10px] uppercase tracking-wide text-black/40">
							{name} · {items.length}
							{dropped[name] ? ` · ${dropped[name]} not shown` : ""}
						</div>
						<div className="space-y-1">
							{items.slice(0, MAX_SHOWN).map((element) => (
								<div
									key={element.ref}
									data-testid={`element-${element.ref}`}
									className={`flex items-center gap-2 rounded-lg border px-2 py-1.5 text-xs ${
										selectedRef === element.ref
											? "border-[#7c63f5] bg-[#efeaff]"
											: "border-black/10 bg-white"
									}`}
								>
									<button
										type="button"
										onClick={() => onSelect(element.ref)}
										className="rounded bg-black/5 px-1.5 py-0.5 font-mono text-[10px]"
									>
										{element.ref}
									</button>
									<span className="shrink-0 rounded bg-black/5 px-1 py-0.5 font-mono text-[10px] text-black/55">
										{element.role}
									</span>
									<span className="min-w-0 flex-1 truncate">
										{element.credential !== "none"
											? `Credential field (${element.credential}) — value hidden`
											: element.name || "(no label)"}
									</span>
									{element.confidence === "low" ? (
										<span
											className="text-[10px] text-black/40"
											title="The adapter is not confident it read this element correctly."
										>
											low confidence
										</span>
									) : null}
									{!element.enabled ? (
										<span className="text-[10px] text-black/40">disabled</span>
									) : null}
									{element.actions.includes("click") ? (
										<button
											type="button"
											disabled={
												busy || !canAct || element.credential !== "none"
											}
											title={
												element.credential !== "none"
													? "Credential fields are never typed into by the agent"
													: "Click this control"
											}
											onClick={() => onAct(element)}
											className="rounded bg-black px-2 py-0.5 text-[11px] text-white disabled:opacity-30"
										>
											Click
										</button>
									) : null}
								</div>
							))}
						</div>
					</div>
				);
			})}
			{truncated ? (
				<div className="text-[10px] text-black/45">
					Some groups were capped. The agent sees the same caps, so neither of
					us is working from a different list.
				</div>
			) : null}
		</div>
	);
}

export { clearActivity, phraseFor, pushActivity };
